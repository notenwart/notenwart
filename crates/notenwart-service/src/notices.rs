// SPDX-License-Identifier: AGPL-3.0-or-later
//! What people are told without asking. kernoid keeps the notices, and each person chooses there how they come: in the
//! app, as push, by mail.

use std::sync::{Arc, OnceLock};

use kernoid_platform::{
    jobs::worker::JobContext,
    notify::{
        Cadence, Channel, KindSpec, MAX_TEXT, MAX_TITLE, NewContent, NewNotice, Notify, NotifyError, Texts, Urgency,
    },
};
use notenwart_core::{Language, guests::ending, loans::reminder, news as words};
use notenwart_store::{
    PgConnection, PgPool, begin_with, guests, loans,
    news::{self, Batch, Played},
};
use uuid::Uuid;

use crate::{Error, Result};

/// The program the notices are from.
const PROGRAM: &str = "notenwart";
const LOAN_DUE: &str = "loan.due";
const PARTS: &str = "parts.new";
const PROGRAMME: &str = "programme.changed";
const MARKINGS: &str = "markings.new";
const TEST: &str = "test";
const LINK_ENDING: &str = "guest_link.ending";

/// The way to people. Jobs have it before the server runs, and wait for [`Notices::begin`].
#[derive(Debug, Clone, Default)]
pub struct Notices(Arc<OnceLock<Way>>);

#[derive(Debug)]
struct Way {
    notify: Notify,
    /// The schema of its tables.
    schema: String,
    /// The page of the web app.
    home: String,
}

impl Notices {
    /// Says what kinds there are, and lets notices go from now on.
    pub async fn begin(&self, notify: Notify, schema: String, home: String) -> Result<()> {
        notify.declare(PROGRAM, PROGRAM, &kinds(), false).await?;
        let _ = self.0.set(Way { notify, schema, home });
        Ok(())
    }

    /// Tells one person that notices arrive.
    pub(crate) async fn test(&self, db: &PgPool, account: Uuid) -> Result<()> {
        let way = self.0.get().ok_or(Error::NotYet)?;
        let texts = |language| {
            let (title, text) = match language {
                Language::English => ("Notices from notenwart arrive", "You asked for this on the page “System”."),
                Language::German => ("Hinweise von notenwart kommen an", "Angefordert auf der Seite „System“."),
                Language::Polish => ("Powiadomienia z notenwart docierają", "Wysłano na żądanie ze strony „System”."),
            };
            said((title.into(), text.into()))
        };
        let mut tx = begin_with(db, &way.schema).await?;
        way.tell(&mut tx, account, TEST, format!("test:{}", Uuid::new_v4()), "system", texts).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Tells everyone whose loan is due or whose guest link ends.
    pub(crate) async fn remind(&self, db: &PgPool, job: &JobContext) -> Result<()> {
        let way = self.0.get().ok_or(Error::NotYet)?;
        while !job.is_cancelled() {
            let mut tx = begin_with(db, &way.schema).await?;
            let Some(due) = loans::next_due(&mut tx).await? else { break };
            let texts = |language| said(reminder(language, &due.title, &due.item, &due.due_on, due.overdue));
            way.tell(&mut tx, due.borrower, LOAN_DUE, format!("loan:{}", due.id), "", texts).await?;
            tx.commit().await?;
        }
        while !job.is_cancelled() {
            let mut tx = begin_with(db, &way.schema).await?;
            let Some(link) = guests::next_ending(&mut tx).await? else { break };
            let texts = |language| said(ending(language, &link.name, &link.expires_on));
            let page = format!("ensembles/{}", link.ensemble);
            way.tell(&mut tx, link.by, LINK_ENDING, format!("guest-link:{}", link.id), &page, texts).await?;
            tx.commit().await?;
        }
        Ok(())
    }

    /// Tells the ensembles what is new, once it is quiet: who may see it now, not who might when it happened.
    pub(crate) async fn tell_news(&self, db: &PgPool, job: &JobContext) -> Result<()> {
        let way = self.0.get().ok_or(Error::NotYet)?;
        while !job.is_cancelled() {
            let mut tx = begin_with(db, &way.schema).await?;
            let Some(batch) = news::next(&mut tx).await? else { break };
            match batch.kind.as_str() {
                "programme" => way.programme(&mut tx, &batch).await?,
                "markings" => way.markings(&mut tx, &batch).await?,
                _ => way.parts(&mut tx, &batch).await?,
            }
            news::told(&mut *tx, &batch).await?;
            tx.commit().await?;
        }
        Ok(())
    }
}

impl Way {
    async fn parts(&self, tx: &mut PgConnection, batch: &Batch) -> Result<()> {
        let played = news::players(&mut *tx, batch).await?;
        for theirs in played.chunk_by(|one, next| one.account == next.account) {
            let works: Vec<(String, Vec<String>)> = theirs
                .chunk_by(|one, next| one.title == next.title)
                .map(|parts| (parts[0].title.clone(), parts.iter().map(|part| part.label.clone()).collect()))
                .collect();
            let texts = |language| said(words::parts(language, &batch.ensemble_name, &works));
            let page = if let [Played { part, .. }] = theirs { view(*part, batch) } else { String::new() };
            let subject = format!("ensemble:{}", batch.ensemble);
            self.tell(tx, theirs[0].account, PARTS, subject, &page, texts).await?;
        }
        Ok(())
    }

    async fn programme(&self, tx: &mut PgConnection, batch: &Batch) -> Result<()> {
        for concert in news::members(&mut *tx, batch).await? {
            let texts = |language| {
                let (date, time) = (concert.date.as_deref(), concert.time.as_deref());
                let venue = concert.venue.as_deref();
                said(words::programme(language, &batch.ensemble_name, &concert.name, date, time, venue))
            };
            let page = format!("programmes/{}", batch.about);
            self.tell(tx, concert.account, PROGRAMME, format!("programme:{}", batch.about), &page, texts).await?;
        }
        Ok(())
    }

    async fn markings(&self, tx: &mut PgConnection, batch: &Batch) -> Result<()> {
        for played in news::players(&mut *tx, batch).await? {
            let texts = |language| said(words::markings(language, &batch.ensemble_name, &played.title, &played.label));
            let subject = format!("part:{}", batch.about);
            self.tell(tx, played.account, MARKINGS, subject, &view(batch.about, batch), texts).await?;
        }
        Ok(())
    }

    /// Tells someone in the transaction of what they are told about. Whoever cannot be told – their account is gone, or
    /// they got too many today – is left out.
    async fn tell(
        &self,
        tx: &mut PgConnection,
        account: Uuid,
        kind: &str,
        subject: String,
        page: &str,
        texts: impl Fn(Language) -> Texts,
    ) -> Result<()> {
        let texts = Language::ALL.map(|language| (language.code().to_owned(), texts(language))).into();
        let notice = NewNotice {
            recipient: account.to_string(),
            program: PROGRAM.into(),
            kind: kind.into(),
            subject,
            urgency: None,
            // kernoid takes links of https alone: a server without it, to try notenwart, tells without them.
            content: NewContent::Texts {
                texts,
                link: self.home.starts_with("https:").then(|| format!("{}{page}", self.home)),
            },
            expires: None,
        };
        match self.notify.send(tx, notice).await {
            Ok(_) => Ok(()),
            Err(error @ (NotifyError::UnknownRecipient | NotifyError::TooMany)) => {
                tracing::warn!(kind, %error, "somebody was not told");
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }
}

fn kinds() -> [KindSpec; 6] {
    let all = |en: &str, de: &str, pl: &str| {
        [("en".to_owned(), en.to_owned()), ("de".to_owned(), de.to_owned()), ("pl".to_owned(), pl.to_owned())].into()
    };
    let kind = |name: &str, title, group| KindSpec {
        name: name.into(),
        title,
        channels: [Channel::Push, Channel::Mail].into(),
        delivery: Cadence::Now,
        urgency: Urgency::Normal,
        may_be_mandatory: false,
        security: false,
        group,
    };
    [
        kind(
            PARTS,
            all("New music in your ensembles", "Neue Noten in Ihren Ensembles", "Nowe nuty w Twoich zespołach"),
            all("{n} times new music", "{n}-mal neue Noten", "Nowe nuty ({n})"),
        ),
        kind(
            PROGRAMME,
            all("New and changed programmes", "Neue und geänderte Programme", "Nowe i zmienione programy"),
            all("{n} programmes", "{n} Programme", "Programy: {n}"),
        ),
        kind(
            MARKINGS,
            all(
                "Markings of the leaders on your parts",
                "Eintragungen der Leitung in Ihren Stimmen",
                "Oznaczenia prowadzących w Twoich głosach",
            ),
            all(
                "{n} parts with new markings",
                "{n} Stimmen mit neuen Eintragungen",
                "Głosy z nowymi oznaczeniami: {n}",
            ),
        ),
        kind(
            LOAN_DUE,
            all("Printed parts to give back", "Geliehene Noten, die zurückgehen", "Wypożyczone nuty do zwrotu"),
            all(
                "{n} reminders of borrowed parts",
                "{n} Erinnerungen an geliehene Noten",
                "Przypomnienia o zwrocie nut: {n}",
            ),
        ),
        kind(
            LINK_ENDING,
            all(
                "Guest links of yours that end",
                "Eigene Gastlinks, die enden",
                "Twoje linki dla gości, które wygasają",
            ),
            all("{n} guest links that end", "{n} Gastlinks, die enden", "Wygasające linki dla gości: {n}"),
        ),
        kind(
            TEST,
            all("Test notices", "Testhinweise", "Powiadomienia testowe"),
            all("{n} test notices", "{n} Testhinweise", "Powiadomienia testowe: {n}"),
        ),
    ]
}

/// The page of a part in the viewer, with the ensemble's other pieces after it.
fn view(part: Uuid, batch: &Batch) -> String {
    format!("view/{part}?ensemble={}", batch.ensemble)
}

fn said((title, text): (String, String)) -> Texts {
    Texts { title: shortened(title, MAX_TITLE), text: shortened(text, MAX_TEXT), actions: vec![] }
}

/// As long as it may be: kernoid counts bytes.
fn shortened(text: String, most: usize) -> String {
    if text.len() <= most {
        return text;
    }
    let end = text.floor_char_boundary(most - '…'.len_utf8());
    format!("{}…", &text[..end])
}
