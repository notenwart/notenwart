// SPDX-License-Identifier: AGPL-3.0-or-later
//! What is shown to whom in the space of a library, brought in step with the tables, so that aktujo's own interface has
//! the border notenwart's has: a group for the leaders of each ensemble and for each instrument and number played there,
//! and the audience of every document computed from them (docs/rfc/0001-on-kernoid-and-aktujo.md, "Who sees a part").
//!
//! A job does it after every change that matters, always for the whole library: so it can be repeated, and what failed
//! before is made good. It also runs at the start and every hour, for what was changed through aktujo or got lost.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};

use aktujo_server::{Organisation, Organisations};
use aktujo_service::{Audience, Change, DocumentId, Grant, PersonId, SpaceId, StreamId, To};
use kernoid_platform::jobs::{
    Queue,
    kernoid_jobs::{Cron, NewJob, NewSchedule, Outcome, Schedule, time_zone},
    worker::{Handlers, JobContext},
};
use notenwart_core::{Language, NAME, sharing::gets};
use notenwart_store::{
    Db, PgPool, guests, libraries,
    sharing::{self, Key, Shown, Wanted},
};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::{Error, Notices, Place, Result, parsed, role, uuid};

/// The kinds of the jobs.
const SHARE: &str = "notenwart.share";
const EMPTY: &str = "notenwart.empty_bin";
const REMIND: &str = "notenwart.remind";
const NEWS: &str = "notenwart.news";
/// How many days a document nothing names any more stays in the bin.
pub(crate) const DAYS: i32 = 30;
/// How many documents change at once: meanwhile nobody else gets to the space.
const AT_ONCE: usize = 100;
/// The longest name of a group in aktujo, in characters.
const GROUP_NAME: usize = 100;

/// Held while it is written which documents are used, or one goes into the bin or for good: the same file for two works
/// is one document. For the service and the jobs alike.
#[derive(Debug, Clone, Default)]
pub struct Filing(pub(crate) Arc<Mutex<()>>);

/// Asks for the sharing of an organisation's library to be brought in step, soon.
pub(crate) async fn ask(queue: &Queue, organisation: Uuid) {
    let job = NewJob::new(SHARE, json!({ "organisation": organisation })).dedupe(format!("{SHARE}:{organisation}"));
    if let Err(error) = queue.add_now(job).await {
        // The hourly one makes it good; what notenwart itself answers goes by the tables already.
        tracing::error!(%organisation, %error, "the sharing of the library was not asked to be brought in step");
    }
}

/// The jobs on the libraries.
#[derive(Debug, Clone)]
pub struct Upkeep {
    db: Db,
    /// The same, for what there is on a server alone.
    server: PgPool,
    organisations: Arc<Organisations>,
    filing: Filing,
    notices: Notices,
    /// One library at a time: each run reads what is wanted, and writes until the space is so.
    busy: Arc<Mutex<()>>,
}

impl Upkeep {
    pub fn new(db: PgPool, organisations: Arc<Organisations>, filing: Filing, notices: Notices) -> Self {
        Self { db: db.clone().into(), server: db, organisations, filing, notices, busy: Arc::default() }
    }

    /// The handlers of the jobs, for kernoid's worker.
    pub fn handlers(self) -> Handlers {
        let (emptying, reminding, telling) = (self.clone(), self.clone(), self.clone());
        Handlers::new()
            .on_with_limit(SHARE, 1, move |job: JobContext, asked: Value| {
                let upkeep = self.clone();
                async move { outcome(upkeep.share_asked(&job, &asked).await) }
            })
            .on_with_limit(EMPTY, 1, move |job: JobContext, _: Value| {
                let upkeep = emptying.clone();
                async move { outcome(upkeep.empty_bins(&job).await) }
            })
            .on_with_limit(REMIND, 1, move |job: JobContext, _: Value| {
                let upkeep = reminding.clone();
                async move { outcome(upkeep.notices.remind(&upkeep.server, &job).await) }
            })
            .on_with_limit(NEWS, 1, move |job: JobContext, _: Value| {
                let upkeep = telling.clone();
                async move { outcome(upkeep.notices.tell_news(&upkeep.server, &job).await) }
            })
    }

    /// Lets the jobs run by themselves from now on.
    pub async fn schedule(queue: &Queue) -> Result<()> {
        let jobs = |error| Error::Jobs(format!("{error}"));
        let utc = time_zone("UTC").ok_or(Error::Broken)?;
        for (kind, cron) in [(SHARE, "17 * * * *"), (EMPTY, "43 3 * * *"), (REMIND, "7 * * * *"), (NEWS, "* * * * *")] {
            let cron = Cron::parse(cron).map_err(|error| Error::Jobs(error.to_string()))?;
            let schedule = NewSchedule::new(kind, kind, Schedule::cron(cron, utc.clone()));
            queue.schedule_now(schedule.max_attempts(1)).await.map_err(jobs)?;
        }
        queue.add_now(NewJob::new(SHARE, Value::Null).dedupe(SHARE)).await.map_err(jobs)?;
        Ok(())
    }

    async fn share_asked(&self, job: &JobContext, asked: &Value) -> Result<()> {
        let organisations = match asked["organisation"].as_str() {
            Some(organisation) => vec![uuid(organisation)?],
            None => libraries::organisations(&self.db).await?,
        };
        let mut failed = None;
        for organisation in organisations {
            if job.is_cancelled() {
                return Err(Error::Stopped);
            }
            if let Err(error) = self.share(organisation).await {
                tracing::warn!(%organisation, %error, "the sharing of a library is not in step");
                failed = Some(error);
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// Brings groups and audiences of a library in step with the tables. First nobody sees too much any more, then
    /// everybody enough. That takes a while, and the tables change meanwhile: so they are read again before each step that
    /// shows something, or it would give back what was just taken away.
    async fn share(&self, id: Uuid) -> Result<()> {
        let _busy = self.busy.lock().await;
        let Some(library) = libraries::find(&self.db, id).await? else { return Ok(()) };
        let wanted = sharing::wanted(&self.server, id).await?;
        let language = Language::of_code(&library.language).ok_or(Error::Broken)?;
        let organisation = self.organisations.get(&id.to_string()).await?;
        let (space, staff) = (parsed(&library.space)?, parsed(&library.staff)?);
        // The space is never waited for outside of `blocking`: whoever has it may need this thread to go on.
        let (mut sharing, made) = blocking(move || {
            let mut sharing = Sharing::new(organisation, space, staff, wanted)?;
            sharing.read(language)?;
            sharing.take_out()?;
            let made = sharing.make_groups()?;
            Ok((sharing, made))
        })
        .await?;
        for (key, group) in made {
            sharing::insert_group(&self.server, id, key, &group.to_string()).await?;
            sharing.groups.insert(key, group);
        }
        loop {
            // Nothing goes into the bin or comes out of it between reading and writing.
            let _filing = self.filing.0.lock().await;
            sharing.wanted = sharing::wanted(&self.server, id).await?;
            let (back, binned, is_done) = blocking(move || {
                let (binned, is_done) = sharing.show()?;
                Ok((sharing, binned, is_done))
            })
            .await?;
            sharing = back;
            sharing::are_binned(&self.db, &binned).await?;
            if is_done {
                break;
            }
        }
        sharing.wanted = sharing::wanted(&self.server, id).await?;
        let (gone, failed) = blocking(move || {
            sharing.read(language)?;
            sharing.put_in()?;
            Ok((sharing.remove_groups()?, sharing.refused.len()))
        })
        .await?;
        sharing::remove_groups(&self.server, &gone).await?;
        if failed > 0 { Err(Error::NotShown(failed)) } else { Ok(()) }
    }

    /// Deletes for good what has been in the bins long enough.
    async fn empty_bins(&self, job: &JobContext) -> Result<()> {
        guests::forget(&self.server, DAYS).await?;
        for id in libraries::organisations(&self.db).await? {
            let Some(library) = libraries::find(&self.db, id).await? else { continue };
            let old = sharing::long_binned(&self.db, id, DAYS).await?;
            if old.is_empty() {
                continue;
            }
            let organisation = self.organisations.get(&id.to_string()).await?;
            for document in old {
                if job.is_cancelled() {
                    return Err(Error::Stopped);
                }
                // One at a time, so that whoever uploads the same file meanwhile does not wait long for all of them.
                let _filing = self.filing.0.lock().await;
                if !sharing::long_binned(&self.db, id, DAYS).await?.contains(&document) {
                    continue;
                }
                let (organisation, space): (_, SpaceId) = (organisation.clone(), parsed(&library.space)?);
                let purged: DocumentId = parsed(&document)?;
                blocking(move || purge(&Place::Server(organisation), &space, &purged)).await?;
                sharing::unbin(&self.db, &[document]).await?;
            }
        }
        Ok(())
    }
}

/// Deletes a document for good if it is still in the bin and may go.
pub(crate) fn purge(organisation: &Place, space: &SpaceId, document: &DocumentId) -> Result<()> {
    let mut workspace = organisation.lock();
    if workspace.document(space, document).is_ok_and(|found| found.trashed && !found.is_locked()) {
        workspace.purge(space, document)?;
        drop(workspace);
        organisation.written();
    }
    Ok(())
}

fn outcome(done: Result<()>) -> Outcome {
    match done {
        Ok(()) => Outcome::Done,
        Err(error) => Outcome::error(error),
    }
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work).await?
}

/// Whom a document is shown to when no ensemble plays it.
pub(crate) fn staff_only(staff: &StreamId) -> Audience {
    Audience { grants: [Grant::to(To::Group { group: staff.clone() })].into() }
}

/// A group as it should be.
#[derive(Debug, Default)]
struct Belongs {
    name: String,
    persons: BTreeSet<PersonId>,
}

/// One run for one library.
struct Sharing {
    organisation: Arc<Organisation>,
    space: SpaceId,
    staff: StreamId,
    wanted: Wanted,
    /// The groups there are.
    groups: BTreeMap<Key, StreamId>,
    /// Those there should be.
    belong: BTreeMap<Key, Belongs>,
    /// The persons of the accounts in the library.
    persons: HashMap<Uuid, PersonId>,
    /// The documents this run is done with, each once: one that changes again is the next run's.
    seen: BTreeSet<DocumentId>,
    /// Those of them that could not be changed.
    refused: BTreeSet<DocumentId>,
    /// The server's own person. It is in every group: aktujo does not take the last person out of one.
    server: PersonId,
}

impl Sharing {
    fn new(organisation: Arc<Organisation>, space: SpaceId, staff: StreamId, wanted: Wanted) -> Result<Self> {
        let server = organisation.lock().me(&space)?;
        let groups = wanted.groups.iter().map(|group| Ok((group.key, parsed(&group.space_group)?)));
        Ok(Self {
            groups: groups.collect::<Result<_>>()?,
            organisation,
            space,
            staff,
            wanted,
            belong: BTreeMap::new(),
            persons: HashMap::new(),
            seen: BTreeSet::new(),
            refused: BTreeSet::new(),
            server,
        })
    }

    /// Finds out who the accounts are, and so who belongs into which group.
    fn read(&mut self, language: Language) -> Result<()> {
        self.belong.clear();
        self.persons.clear();
        let mut leading = BTreeSet::new();
        for (account, member) in self.organisation.members(&self.space)? {
            let Some(account) = account else { continue };
            let account = uuid(&account)?;
            if role(&member.role).can_lead() {
                leading.insert(account);
            }
            self.persons.insert(account, parsed(&member.person)?);
        }
        for seat in &self.wanted.seats {
            let Some(person) = self.persons.get(&seat.account) else { continue };
            // A role given through aktujo counts too.
            if seat.key.instrument.is_none() && !leading.contains(&seat.account) {
                continue;
            }
            let belongs = self.belong.entry(seat.key).or_default();
            belongs.name = group_name(&seat.ensemble_name, seat.instrument_name.as_deref(), seat.key.number, language);
            belongs.persons.extend([person.clone(), self.server.clone()]);
        }
        // One that was removed through aktujo is made anew.
        let workspace = self.organisation.lock();
        self.groups.retain(|_, group| workspace.group(&self.space, group).is_ok());
        Ok(())
    }

    /// Takes everyone out of the groups who does not belong there any more.
    fn take_out(&self) -> Result<()> {
        let nobody = [self.server.clone()].into();
        for (key, group) in &self.groups {
            let mut workspace = self.organisation.lock();
            let there = workspace.group(&self.space, group)?.persons.clone();
            let belong = self.belong.get(key).map_or(&nobody, |belongs| &belongs.persons);
            if !there.contains(&self.server) {
                workspace.add_to_group(&self.space, group, &self.server)?;
            }
            for person in there.difference(belong) {
                workspace.remove_from_group(&self.space, group, person)?;
            }
        }
        self.organisation.syncer().written();
        Ok(())
    }

    /// Makes the groups that are missing; nothing is shown to them yet.
    fn make_groups(&self) -> Result<Vec<(Key, StreamId)>> {
        let mut made = Vec::new();
        for (key, belongs) in &self.belong {
            if !self.groups.contains_key(key) {
                let persons: Vec<PersonId> = belongs.persons.iter().cloned().collect();
                let group = self.organisation.lock().make_group(&self.space, &belongs.name, &persons, false)?;
                made.push((*key, group));
            }
        }
        Ok(made)
    }

    /// Shows documents to whom they are for, some at a time. What went into the bin, and whether that was all.
    fn show(&mut self) -> Result<(Vec<String>, bool)> {
        let mut changes: BTreeMap<DocumentId, Vec<Change>> = BTreeMap::new();
        let mut binned = Vec::new();
        {
            let workspace = self.organisation.lock();
            let mut named: BTreeMap<DocumentId, Audience> = BTreeMap::new();
            for shown in &self.wanted.shown {
                let audience = named.entry(parsed(&shown.document)?).or_insert_with(|| staff_only(&self.staff));
                audience.grants.extend(self.audience(shown).grants);
            }
            for (document, audience) in &named {
                // One that was deleted through aktujo is not there any more.
                if workspace.document(&self.space, document).is_ok_and(|found| found.audience != *audience) {
                    changes.insert(document.clone(), vec![Change::Audience(audience.clone())]);
                }
            }
            let staff = staff_only(&self.staff);
            for (text, is_there) in &self.wanted.binned {
                let document: DocumentId = parsed(text)?;
                // One that somebody took out again stays out.
                if let Ok(found) = workspace.document(&self.space, &document)
                    && (found.trashed || !is_there)
                {
                    let audience = (found.audience != staff).then(|| Change::Audience(staff.clone()));
                    let change: Vec<_> =
                        audience.into_iter().chain((!found.trashed).then_some(Change::Trash)).collect();
                    if !change.is_empty() {
                        changes.insert(document.clone(), change);
                    }
                }
                if !is_there && !self.seen.contains(&document) {
                    binned.push(document);
                }
            }
            // Whatever nothing names any more, for whatever reason, is no ensemble's.
            let ours: BTreeSet<&StreamId> = self.groups.values().collect();
            for found in workspace.documents(&self.space)?.into_iter().chain(workspace.trashed(&self.space)?) {
                let is_ours = |grant: &Grant| matches!(&grant.to, To::Group { group } if ours.contains(group));
                if !named.contains_key(&found.id) && found.audience.grants.iter().any(is_ours) {
                    changes.entry(found.id.clone()).or_insert_with(|| vec![Change::Audience(staff.clone())]);
                }
            }
        }
        changes.retain(|document, _| !self.seen.contains(document));
        let later = changes.keys().nth(AT_ONCE).cloned().map(|first| changes.split_off(&first)).unwrap_or_default();
        self.seen.extend(changes.keys().cloned());
        let some = changes
            .into_iter()
            .flat_map(|(document, changes)| changes.into_iter().map(move |change| (document.clone(), change)));
        self.change(some.collect())?;
        binned.retain(|document| !later.contains_key(document) && !self.refused.contains(document));
        Ok((binned.iter().map(ToString::to_string).collect(), later.is_empty()))
    }

    /// Changes documents at once. Those that are refused are left out.
    fn change(&mut self, mut some: Vec<(DocumentId, Change)>) -> Result<()> {
        while !some.is_empty() {
            let answer = self.organisation.lock().change(&self.space, &some);
            match answer {
                Ok(_) => break,
                Err(aktujo_service::Refused { document: Some(document), error }) => {
                    tracing::error!(%document, %error, "a document is not shown to whom it is for");
                    some.retain(|(other, _)| *other != document);
                    self.refused.insert(document);
                }
                Err(answer) => return Err(answer.error.into()),
            }
        }
        Ok(())
    }

    fn audience(&self, shown: &Shown) -> Audience {
        let mut audience = staff_only(&self.staff);
        for (key, group) in &self.groups {
            let is_for = match key.instrument {
                // Leaders see everything of their ensembles.
                None => true,
                Some(instrument) => gets((instrument, key.number), (shown.instrument, shown.number)),
            };
            if is_for && self.belong.contains_key(key) && shown.ensembles.contains(&key.ensemble) {
                audience.grants.insert(Grant::to(To::Group { group: group.clone() }));
            }
        }
        for person in shown.accounts.iter().filter_map(|account| self.persons.get(account)) {
            audience.grants.insert(Grant::to(To::Person { person: person.clone() }));
        }
        audience
    }

    /// Puts everyone into the groups they belong into, under the name these have now.
    fn put_in(&self) -> Result<()> {
        for (key, belongs) in &self.belong {
            let Some(group) = self.groups.get(key) else { continue };
            let mut workspace = self.organisation.lock();
            let there = workspace.group(&self.space, group)?.persons.clone();
            for person in belongs.persons.difference(&there) {
                workspace.add_to_group(&self.space, group, person)?;
            }
            if workspace.group(&self.space, group)?.name != belongs.name {
                workspace.rename_group(&self.space, group, &belongs.name)?;
            }
        }
        Ok(())
    }

    /// Removes the groups nobody belongs into any more; the ones that are gone.
    fn remove_groups(&self) -> Result<Vec<String>> {
        let mut gone = Vec::new();
        for group in &self.wanted.groups {
            let there = self.groups.get(&group.key).filter(|there| there.to_string() == group.space_group);
            match there {
                Some(_) if self.belong.contains_key(&group.key) => continue,
                Some(there) => self.organisation.lock().remove_group(&self.space, there)?,
                // It is gone already.
                None => {}
            }
            gone.push(group.space_group.clone());
        }
        self.organisation.syncer().written();
        Ok(gone)
    }
}

/// What a group is called: people see it in aktujo, where they are asked whom to show something to.
fn group_name(ensemble: &str, instrument: Option<&str>, number: Option<i16>, language: Language) -> String {
    let who = match (instrument, number) {
        (Some(instrument), Some(number)) => format!("{instrument} {number}"),
        (Some(instrument), None) => instrument.to_owned(),
        (None, _) if language == Language::German => "Leitung".to_owned(),
        (None, _) if language == Language::Polish => "Prowadzący".to_owned(),
        (None, _) => "Leaders".to_owned(),
    };
    // Whom it is of counts more than the end of a long name.
    let who: String = who.chars().take(GROUP_NAME / 2).collect();
    let left = GROUP_NAME.min(NAME) - who.chars().count() - 3;
    let ensemble: String = ensemble.chars().take(left).collect();
    format!("{} – {}", ensemble.trim(), who.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_have_names_aktujo_takes() {
        let name = |ensemble: &str, instrument, number| group_name(ensemble, instrument, number, Language::English);
        assert_eq!(name("Band", Some("Horn"), Some(2)), "Band – Horn 2");
        assert_eq!(name("Band", Some("Horn"), None), "Band – Horn");
        assert_eq!(name("Band", None, None), "Band – Leaders");
        let long = name(&"é".repeat(120), Some(&"ü".repeat(120)), Some(3));
        assert_eq!(long.chars().count(), 100);
    }
}
