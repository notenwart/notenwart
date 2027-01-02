// SPDX-License-Identifier: AGPL-3.0-or-later
//! For admins: what this server can do, how much the library holds, and the steps of setting it up.

use notenwart_store::libraries::{self, Holds};

use crate::{Caller, Refusal, Result, Service, uuid};

/// A step of setting a library up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Logo,
    Instruments,
    Ensembles,
    People,
    Music,
    Mail,
    Notice,
    Backups,
}

impl Step {
    /// In the order they are done.
    const ALL: [Step; 8] = [
        Step::Logo,
        Step::Instruments,
        Step::Ensembles,
        Step::People,
        Step::Music,
        Step::Mail,
        Step::Notice,
        Step::Backups,
    ];

    /// Not every library needs it.
    pub fn is_optional(self) -> bool {
        self == Step::Logo
    }

    /// The name of one that admins tick; the others are seen from the data.
    pub fn ticked(self) -> Option<&'static str> {
        match self {
            Step::Instruments => Some("instruments"),
            Step::Notice => Some("notice"),
            Step::Backups => Some("backups"),
            Step::Logo | Step::Ensembles | Step::People | Step::Music | Step::Mail => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct System {
    pub public_url: String,
    /// Whether kernoid has a server that takes its mail.
    pub mail: bool,
    /// Whether scans are read.
    pub ocr: bool,
    /// Whether an AI elsewhere looks at first pages.
    pub ai: bool,
    pub largest_upload: usize,
    pub people: usize,
    pub holds: Holds,
    /// With whether it is done.
    pub steps: Vec<(Step, bool)>,
}

impl Service {
    pub async fn system(&self, caller: &Caller) -> Result<System> {
        let server = self.server()?;
        let here = self.as_admin(caller).await?;
        let people = self.people(caller).await?.len();
        let holds = libraries::holds(&self.db, here.id).await?;
        let is_done = |step: Step| match step {
            Step::Logo => here.logo.is_some(),
            Step::Ensembles => holds.ensembles > 0,
            Step::People => people > 1,
            Step::Music => holds.parts > 0,
            Step::Mail => server.mail,
            Step::Instruments | Step::Notice | Step::Backups => {
                step.ticked().is_some_and(|name| holds.steps_done.iter().any(|done| done == name))
            }
        };
        Ok(System {
            public_url: server.public_url.to_string(),
            mail: server.mail,
            ocr: self.reader.ocr(),
            ai: self.ai.is_some(),
            largest_upload: self.largest_upload,
            people,
            steps: Step::ALL.map(|step| (step, is_done(step))).into(),
            holds,
        })
    }

    pub async fn tick(&self, caller: &Caller, step: Step, done: bool) -> Result<()> {
        let here = self.as_admin(caller).await?;
        let name = step.ticked().ok_or(Refusal::Step)?;
        libraries::tick(&self.db, here.id, name, done).await?;
        Ok(())
    }

    /// Tells whoever asks that notices arrive, on every way they chose for their account.
    pub async fn try_notice(&self, caller: &Caller) -> Result<()> {
        self.as_admin(caller).await?;
        self.server()?.notices.test(&self.server()?.db, uuid(&caller.account.id)?).await
    }
}
