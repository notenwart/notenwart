// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ensembles: who is in them, who leads, what they play. The staff looks after all of them, whoever leads one after its
//! members and works. A member sees nobody else there: pupils are often minors.

use std::collections::{BTreeSet, HashMap, HashSet};

use notenwart_core::{Role, works::check_number, works::text};
use notenwart_store::{
    Tx,
    ensembles::{self, Ensemble, Played, Plays},
    instruments, is_taken, news,
    sharing::{self, Granted},
};
use uuid::Uuid;

use crate::{Caller, Error, Here, ProgrammeView, Refusal, Result, Service, blocking, uuid, valid_name};

/// An ensemble, and whether whoever asks looks after it.
#[derive(Debug, Clone)]
pub struct EnsembleView {
    pub ensemble: Ensemble,
    pub manages: bool,
}

#[derive(Debug, Clone)]
pub struct EnsembleMember {
    pub account: Uuid,
    pub name: String,
    pub leads: bool,
    pub plays: Vec<Plays>,
}

#[derive(Debug, Clone)]
pub struct EnsembleDetail {
    pub view: EnsembleView,
    /// For whoever does not look after it, themselves alone.
    pub members: Vec<EnsembleMember>,
    pub works: Vec<Played>,
    /// By date.
    pub programmes: Vec<ProgrammeView>,
}

/// One more part for one member.
#[derive(Debug, Clone)]
pub struct GrantView {
    /// Of the member.
    pub name: String,
    pub granted: Granted,
}

/// An ensemble someone is in, with what they see of its works.
#[derive(Debug, Clone)]
pub struct MyEnsemble {
    pub view: EnsembleView,
    pub works: Vec<MyWork>,
    /// By date.
    pub programmes: Vec<ProgrammeView>,
}

#[derive(Debug, Clone)]
pub struct MyWork {
    pub id: Uuid,
    pub title: String,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub parts: Vec<MyPart>,
}

#[derive(Debug, Clone)]
pub struct MyPart {
    pub id: Uuid,
    pub label: String,
    pub pages: i32,
    /// When its PDF was made, as in RFC 3339.
    pub updated_at: String,
    /// When something was last written on it that they see, as in RFC 3339.
    pub marked_at: Option<String>,
}

/// Someone who can be put into an ensemble.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub account: Uuid,
    pub name: String,
}

impl Service {
    /// The ensembles: for the staff all of them, for everybody else their own.
    pub async fn ensembles(&self, caller: &Caller) -> Result<Vec<EnsembleView>> {
        let here = self.here(caller).await?;
        let all = ensembles::list(&self.db, here.id, uuid(&caller.account.id)?, None).await?;
        let shown = all.into_iter().filter(|ensemble| here.role.is_staff() || ensemble.is_in);
        Ok(shown.map(|ensemble| view(&here, ensemble)).collect())
    }

    pub async fn ensemble(&self, caller: &Caller, id: Uuid) -> Result<EnsembleDetail> {
        let here = self.here(caller).await?;
        let view = self.seen(&here, id).await?;
        let mut members = ensembles::members(&self.db, id).await?;
        if !view.manages {
            let me = uuid(&caller.account.id)?;
            members.retain(|(member, _)| member.account == me);
        }
        let names = self.names(&here).await?;
        let mut members: Vec<EnsembleMember> = members
            .into_iter()
            .map(|(member, plays)| EnsembleMember {
                account: member.account,
                name: names.get(&member.account).cloned().unwrap_or_default(),
                leads: member.leads,
                plays,
            })
            .collect();
        members.sort_by_cached_key(|member| (!member.leads, member.name.to_lowercase()));
        let works = ensembles::works(&self.db, id).await?;
        Ok(EnsembleDetail { view, members, works, programmes: self.programmes(&[id]).await? })
    }

    pub async fn add_ensemble(&self, caller: &Caller, name: &str, about: Option<String>) -> Result<EnsembleView> {
        let here = self.as_staff(caller).await?;
        let (name, about) = (valid_name(name)?, text(about));
        let mut tx = self.db.begin().await?;
        let id = ensembles::insert(&mut tx, here.id, &name, about.as_deref()).await.map_err(named)?;
        if here.is_on_device() {
            // There is nobody else to play in it or to lead it, and whoever leads sees every part.
            ensembles::put_member(&mut tx, id, uuid(&caller.account.id)?, true).await?;
        }
        tx.commit().await?;
        self.seen(&here, id).await
    }

    pub async fn change_ensemble(
        &self,
        caller: &Caller,
        id: Uuid,
        name: &str,
        about: Option<String>,
    ) -> Result<EnsembleView> {
        let here = self.managing(caller, id).await?;
        ensembles::update(&self.db, id, &valid_name(name)?, text(about).as_deref()).await.map_err(named)?;
        // Its groups are called after it.
        self.share(&here).await;
        self.seen(&here, id).await
    }

    /// Deletes an ensemble; its members and works stay in the library.
    pub async fn remove_ensemble(&self, caller: &Caller, id: Uuid) -> Result<()> {
        let here = self.as_staff(caller).await?;
        self.seen(&here, id).await?;
        ensembles::remove(&self.db, id).await?;
        self.share(&here).await;
        Ok(())
    }

    /// Everyone in the library who is not in the ensemble yet, by name, for whoever looks after it.
    pub async fn candidates(&self, caller: &Caller, id: Uuid) -> Result<Vec<Candidate>> {
        let here = self.managing(caller, id).await?;
        let there = ensembles::members(&self.db, id).await?;
        let there: HashSet<Uuid> = there.into_iter().map(|(member, _)| member.account).collect();
        let roles = self.roles(&here).await?;
        let names = self.names(&here).await?.into_iter();
        let free = names.filter(|(account, _)| roles.contains_key(account) && !there.contains(account));
        let mut free: Vec<Candidate> = free.map(|(account, name)| Candidate { account, name }).collect();
        free.sort_by_cached_key(|candidate| candidate.name.to_lowercase());
        Ok(free)
    }

    /// Puts someone of the library into an ensemble, or changes what they play there. Who leads is the staff's to say.
    pub async fn put_member(
        &self,
        caller: &Caller,
        id: Uuid,
        account: Uuid,
        leads: bool,
        plays: Vec<Plays>,
    ) -> Result<EnsembleMember> {
        let here = self.managing(caller, id).await?;
        // Nobody takes them out of the library, or their role, meanwhile.
        let _changing = self.changing.lock().await;
        let space = here.space.clone();
        let role = blocking(caller, move |organisation, _| organisation.role_of(&space, &account.to_string()));
        let role = role.await?.ok_or(Refusal::UnknownPerson)?;
        let led = ensembles::leads(&self.db, id, account).await?.unwrap_or(false);
        if leads != led && !here.role.is_staff() {
            return Err(Refusal::NeedsStaff.into());
        }
        if leads && role == Role::Member {
            return Err(Refusal::MembersDoNotLead.into());
        }
        self.check_plays(&here, &plays).await?;
        let mut tx = self.db.begin().await?;
        ensembles::put_member(&mut tx, id, account, leads).await?;
        for plays in &plays {
            ensembles::add_plays(&mut tx, id, account, plays.instrument, plays.number).await?;
        }
        tx.commit().await?;
        self.share(&here).await;
        let name = self.names(&here).await?.remove(&account).unwrap_or_default();
        Ok(EnsembleMember { account, name, leads, plays })
    }

    /// Whether these are instruments of the library, with numbers there can be, and none twice.
    pub(crate) async fn check_plays(&self, here: &Here, plays: &[Plays]) -> Result<()> {
        for plays in plays {
            check_number(plays.number)?;
        }
        if plays.iter().collect::<HashSet<_>>().len() != plays.len() {
            return Err(Refusal::PlaysTwice.into());
        }
        let named: BTreeSet<Uuid> = plays.iter().map(|plays| plays.instrument).collect();
        let named: Vec<Uuid> = named.into_iter().collect();
        if instruments::count_of(&self.db, here.id, &named).await? != named.len() as i64 {
            return Err(Refusal::NoSuchInstrument.into());
        }
        Ok(())
    }

    /// Takes someone out of an ensemble; whoever leads it, only the staff.
    pub async fn remove_member(&self, caller: &Caller, id: Uuid, account: Uuid) -> Result<()> {
        let here = self.managing(caller, id).await?;
        let leads = ensembles::leads(&self.db, id, account).await?.ok_or(Refusal::UnknownPerson)?;
        if leads && !here.role.is_staff() {
            return Err(Refusal::NeedsStaff.into());
        }
        ensembles::remove_member(&self.db, id, account).await?;
        self.share(&here).await;
        Ok(())
    }

    /// Gives works to an ensemble, all or none; those it has stay. A leader gives what they know: works of the ensembles
    /// they lead. All others are the staff's to give.
    pub async fn give_works(&self, caller: &Caller, id: Uuid, works: &[Uuid]) -> Result<()> {
        let here = self.managing(caller, id).await?;
        let mut tx = self.db.begin().await?;
        self.give(&mut tx, &here, id, works).await?;
        tx.commit().await?;
        self.share(&here).await;
        Ok(())
    }

    pub(crate) async fn give(&self, db: &mut Tx, here: &Here, id: Uuid, works: &[Uuid]) -> Result<()> {
        let wanted: BTreeSet<Uuid> = works.iter().copied().collect();
        if !here.role.is_staff() {
            let asker = uuid(&here.caller.account.id)?;
            if sharing::led_works(&mut *db, asker, works).await?.len() != wanted.len() {
                return Err(Refusal::UnknownWork.into());
            }
        }
        let (there, new) = ensembles::add_works(&mut *db, here.id, id, works).await?;
        if there != wanted.len() as i64 {
            return Err(Refusal::UnknownWork.into());
        }
        news::works_given(db, id, &new, uuid(&here.caller.account.id)?).await?;
        Ok(())
    }

    /// Takes a work from an ensemble; it stays in the library.
    pub async fn take_work(&self, caller: &Caller, id: Uuid, work: Uuid) -> Result<()> {
        let here = self.managing(caller, id).await?;
        let mut tx = self.db.begin().await?;
        if !ensembles::remove_work(&mut tx, id, work).await? {
            return Err(Refusal::UnknownWork.into());
        }
        tx.commit().await?;
        self.share(&here).await;
        Ok(())
    }

    /// The single parts granted to its members, for whoever looks after it.
    pub async fn grants(&self, caller: &Caller, id: Uuid) -> Result<Vec<GrantView>> {
        let here = self.managing(caller, id).await?;
        let grants = sharing::grants(&self.server()?.db, id).await?;
        let names = self.names(&here).await?;
        let view =
            |granted: Granted| GrantView { name: names.get(&granted.account).cloned().unwrap_or_default(), granted };
        Ok(grants.into_iter().map(view).collect())
    }

    /// Grants one more part of a work the ensemble plays to someone in it – the full score to who accompanies –, for as
    /// long as both stay.
    pub async fn grant(&self, caller: &Caller, id: Uuid, account: Uuid, part: Uuid) -> Result<()> {
        let here = self.managing(caller, id).await?;
        let (by, mut tx) = (uuid(&caller.account.id)?, self.db.begin().await?);
        if !sharing::grant(tx.server().ok_or(Refusal::ServerOnly)?, id, account, part, by).await? {
            return Err(Refusal::NotGrantable.into());
        }
        news::part_granted(&mut tx, id, account, part, by).await?;
        tx.commit().await?;
        self.share(&here).await;
        Ok(())
    }

    pub async fn take_back(&self, caller: &Caller, id: Uuid, account: Uuid, part: Uuid) -> Result<()> {
        let here = self.managing(caller, id).await?;
        if !sharing::take_back(&self.server()?.db, id, account, part).await? {
            return Err(Refusal::UnknownGrant.into());
        }
        self.share(&here).await;
        Ok(())
    }

    /// The music of whoever asks: their ensembles by name, each with its works they have parts of.
    pub async fn music(&self, caller: &Caller) -> Result<Vec<MyEnsemble>> {
        let here = self.here(caller).await?;
        let me = uuid(&caller.account.id)?;
        let all = ensembles::list(&self.db, here.id, me, None).await?;
        let mut mine: Vec<MyEnsemble> = all
            .into_iter()
            .filter(|ensemble| ensemble.is_in)
            .map(|ensemble| MyEnsemble { view: view(&here, ensemble), works: Vec::new(), programmes: Vec::new() })
            .collect();
        let ids: Vec<Uuid> = mine.iter().map(|mine| mine.view.ensemble.id).collect();
        for programme in self.programmes(&ids).await? {
            let ensemble = programme.programme.ensemble;
            if let Some(ensemble) = mine.iter_mut().find(|mine| mine.view.ensemble.id == ensemble) {
                ensemble.programmes.push(programme);
            }
        }
        for seen in sharing::visible(&self.db, here.id, me, here.role.can_lead()).await? {
            let Some(ensemble) = mine.iter_mut().find(|mine| mine.view.ensemble.id == seen.ensemble) else { continue };
            let part = MyPart {
                id: seen.part,
                label: seen.label,
                pages: seen.pages,
                updated_at: seen.updated_at,
                marked_at: seen.marked_at,
            };
            // They come in the order of the works.
            match ensemble.works.last_mut().filter(|work| work.id == seen.work) {
                Some(work) => work.parts.push(part),
                None => ensemble.works.push(MyWork {
                    id: seen.work,
                    title: seen.title,
                    composer: seen.composer,
                    arranger: seen.arranger,
                    parts: vec![part],
                }),
            }
        }
        Ok(mine)
    }

    /// An ensemble, if whoever asks may know of it.
    pub(crate) async fn seen(&self, here: &Here, id: Uuid) -> Result<EnsembleView> {
        let asker = uuid(&here.caller.account.id)?;
        let found = ensembles::list(&self.db, here.id, asker, Some(id)).await?.pop();
        let found = found.filter(|ensemble| here.role.is_staff() || ensemble.is_in);
        Ok(view(here, found.ok_or(Refusal::UnknownEnsemble)?))
    }

    /// The library, for whoever looks after an ensemble.
    pub(crate) async fn managing(&self, caller: &Caller, id: Uuid) -> Result<Here> {
        let here = self.here(caller).await?;
        if self.seen(&here, id).await?.manages { Ok(here) } else { Err(Refusal::NeedsLeading.into()) }
    }

    /// The names of the organisation's accounts.
    pub(crate) async fn names(&self, here: &Here) -> Result<HashMap<Uuid, String>> {
        if here.is_on_device() {
            let account = &here.caller.account;
            return Ok([(uuid(&account.id)?, account.name.clone())].into());
        }
        let accounts = self.accounts(here.id).await?;
        Ok(accounts.into_iter().map(|account| (account.id, account.display_name)).collect())
    }
}

/// Whoever leads needs a role that can: one given through aktujo counts too.
fn view(here: &Here, ensemble: Ensemble) -> EnsembleView {
    let manages = here.role.is_staff() || (here.role == Role::Leader && ensemble.leads);
    EnsembleView { ensemble, manages }
}

fn named(error: notenwart_store::Error) -> Error {
    if is_taken(&error) { Refusal::NameTaken.into() } else { error.into() }
}
