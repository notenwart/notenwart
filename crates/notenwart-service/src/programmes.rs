// SPDX-License-Identifier: AGPL-3.0-or-later
//! The concerts of an ensemble. Whoever may know of the ensemble sees them, whoever looks after it changes them.

use std::collections::HashMap;

use notenwart_core::programmes::{Details, Entry, order};
use notenwart_store::{
    news,
    programmes::{self, Item, Programme},
};
use uuid::Uuid;

use crate::{Caller, Here, Refusal, Result, Service, uuid};

/// A concert with what is played there.
#[derive(Debug, Clone)]
pub struct ProgrammeView {
    pub programme: Programme,
    pub items: Vec<Item>,
}

impl Service {
    pub async fn programme(&self, caller: &Caller, id: Uuid) -> Result<ProgrammeView> {
        let here = self.here(caller).await?;
        let ensemble = self.ensemble_of(&here, id).await?;
        self.programme_of(ensemble, id).await
    }

    pub async fn add_programme(&self, caller: &Caller, ensemble: Uuid, details: Details) -> Result<ProgrammeView> {
        self.managing(caller, ensemble).await?;
        let mut tx = self.db.begin().await?;
        let id = programmes::insert(&mut tx, ensemble, &details.clean()?).await?;
        news::programme_changed(&mut tx, ensemble, id, uuid(&caller.account.id)?).await?;
        tx.commit().await?;
        self.programme_of(ensemble, id).await
    }

    pub async fn change_programme(&self, caller: &Caller, id: Uuid, details: Details) -> Result<ProgrammeView> {
        let (_, ensemble) = self.managing_programme(caller, id).await?;
        let mut tx = self.db.begin().await?;
        programmes::update(&mut tx, id, &details.clean()?).await?;
        news::programme_changed(&mut tx, ensemble, id, uuid(&caller.account.id)?).await?;
        tx.commit().await?;
        self.programme_of(ensemble, id).await
    }

    /// Deletes a programme; its works stay the ensemble's.
    pub async fn remove_programme(&self, caller: &Caller, id: Uuid) -> Result<()> {
        self.managing_programme(caller, id).await?;
        programmes::remove(&self.db, id).await?;
        Ok(())
    }

    /// Sets what is played, in this order. A work the ensemble does not have yet becomes its own, if whoever asks may give
    /// it.
    pub async fn set_order(&self, caller: &Caller, id: Uuid, entries: Vec<Entry>) -> Result<ProgrammeView> {
        let (here, ensemble) = self.managing_programme(caller, id).await?;
        let entries = order(entries)?;
        let work = |entry: &Entry| if let Entry::Work { work, .. } = entry { Some(*work) } else { None };
        let works: Vec<Uuid> = entries.iter().filter_map(work).collect();
        let mut tx = self.db.begin().await?;
        self.give(&mut tx, &here, ensemble, &works).await?;
        if !programmes::set_items(&mut tx, id, &entries).await? {
            return Err(Refusal::UnknownProgramme.into());
        }
        news::programme_changed(&mut tx, ensemble, id, uuid(&caller.account.id)?).await?;
        tx.commit().await?;
        self.share(&here).await;
        self.programme_of(ensemble, id).await
    }

    /// The programmes of these ensembles, by date.
    pub(crate) async fn programmes(&self, ensembles: &[Uuid]) -> Result<Vec<ProgrammeView>> {
        let programmes = programmes::list(&self.db, ensembles).await?;
        let ids: Vec<Uuid> = programmes.iter().map(|programme| programme.id).collect();
        let mut items: HashMap<Uuid, Vec<Item>> = HashMap::new();
        for item in programmes::items(&self.db, &ids).await? {
            items.entry(item.programme).or_default().push(item);
        }
        let with_items = |programme: Programme| {
            let items = items.remove(&programme.id).unwrap_or_default();
            ProgrammeView { programme, items }
        };
        Ok(programmes.into_iter().map(with_items).collect())
    }

    async fn programme_of(&self, ensemble: Uuid, id: Uuid) -> Result<ProgrammeView> {
        let found = self.programmes(&[ensemble]).await?.into_iter().find(|view| view.programme.id == id);
        Ok(found.ok_or(Refusal::UnknownProgramme)?)
    }

    /// The ensemble of a programme, if whoever asks may know of it.
    async fn ensemble_of(&self, here: &Here, id: Uuid) -> Result<Uuid> {
        let ensemble = programmes::ensemble(&self.db, here.id, id).await?.ok_or(Refusal::UnknownProgramme)?;
        let seen = self.seen(here, ensemble).await;
        seen.map_err(|error| match error {
            crate::Error::Refused(Refusal::UnknownEnsemble) => Refusal::UnknownProgramme.into(),
            error => error,
        })?;
        Ok(ensemble)
    }

    async fn managing_programme(&self, caller: &Caller, id: Uuid) -> Result<(Here, Uuid)> {
        let here = self.here(caller).await?;
        let ensemble = self.ensemble_of(&here, id).await?;
        Ok((self.managing(caller, ensemble).await?, ensemble))
    }
}
