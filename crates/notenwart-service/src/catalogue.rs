// SPDX-License-Identifier: AGPL-3.0-or-later
//! The instruments of an organisation and their families, as it names and orders them.

use notenwart_core::{NAME, works::once_each, works::text};
use notenwart_store::{
    instruments::{self, Instrument, InstrumentFamily, Written},
    is_gone, is_taken,
};
use uuid::Uuid;

use crate::{Caller, Error, Here, Refusal, Result, Service, valid_name};

/// The most other names of an instrument.
const ALIASES: usize = 30;
/// The longest key an instrument sounds in, in characters.
const KEY: usize = 10;

impl Service {
    /// The instruments of the library, in its order.
    pub async fn instruments(&self, caller: &Caller) -> Result<Vec<Instrument>> {
        let here = self.here(caller).await?;
        Ok(instruments::list(&self.db, here.id).await?)
    }

    pub async fn families(&self, caller: &Caller) -> Result<Vec<InstrumentFamily>> {
        let here = self.here(caller).await?;
        Ok(instruments::families(&self.db, here.id).await?)
    }

    pub async fn add_family(&self, caller: &Caller, name: &str, sort: Option<i32>) -> Result<InstrumentFamily> {
        let here = self.as_staff(caller).await?;
        let id = instruments::insert_family(&self.db, here.id, &valid_name(name)?, sort).await.map_err(named)?;
        self.family(&here, id).await
    }

    pub async fn change_family(
        &self,
        caller: &Caller,
        id: Uuid,
        name: &str,
        sort: Option<i32>,
    ) -> Result<InstrumentFamily> {
        let here = self.as_staff(caller).await?;
        if !instruments::update_family(&self.db, here.id, id, &valid_name(name)?, sort).await.map_err(named)? {
            return Err(Refusal::UnknownFamily.into());
        }
        self.family(&here, id).await
    }

    /// Deletes a family without instruments.
    pub async fn remove_family(&self, caller: &Caller, id: Uuid) -> Result<()> {
        let here = self.as_staff(caller).await?;
        match instruments::remove_family(&self.db, here.id, id).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(Refusal::UnknownFamily.into()),
            Err(error) if is_gone(&error) => Err(Refusal::InUse.into()),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn add_instrument(&self, caller: &Caller, new: Written) -> Result<Instrument> {
        let here = self.as_staff(caller).await?;
        let new = self.checked_instrument(&here, new).await?;
        let id = instruments::insert_one(&self.db, here.id, &new).await.map_err(named)?;
        self.instrument(&here, id).await
    }

    pub async fn change_instrument(&self, caller: &Caller, id: Uuid, new: Written) -> Result<Instrument> {
        let here = self.as_staff(caller).await?;
        let new = self.checked_instrument(&here, new).await?;
        if !instruments::update(&self.db, here.id, id, &new).await.map_err(named)? {
            return Err(Refusal::UnknownInstrument.into());
        }
        // The groups are called after it.
        self.share(&here).await;
        self.instrument(&here, id).await
    }

    /// Deletes an instrument nothing names: otherwise parts would leave people's stands without a word.
    pub async fn remove_instrument(&self, caller: &Caller, id: Uuid) -> Result<()> {
        let here = self.as_staff(caller).await?;
        if instruments::remove_unused(&self.db, here.id, id).await? {
            return Ok(());
        }
        self.instrument(&here, id).await?;
        Err(Refusal::InUse.into())
    }

    /// Folds an instrument into another: what named it names that one, which is found by its names from then on.
    pub async fn merge_instrument(&self, caller: &Caller, id: Uuid, into: Uuid) -> Result<Instrument> {
        let here = self.as_staff(caller).await?;
        if id == into {
            return Err(Refusal::IntoItself.into());
        }
        let gone = self.instrument(&here, id).await?;
        let stays = match self.instrument(&here, into).await {
            Err(Error::Refused(Refusal::UnknownInstrument)) => return Err(Refusal::NoSuchInstrument.into()),
            found => found?,
        };
        let names = stays.aliases.into_iter().chain([gone.name]).chain(gone.aliases);
        let mut aliases = other_names(&stays.name, names);
        aliases.truncate(ALIASES);
        let mut tx = self.db.begin().await?;
        instruments::merge(&mut tx, id, into, &aliases).await?;
        tx.commit().await?;
        self.share(&here).await;
        self.instrument(&here, into).await
    }

    async fn checked_instrument(&self, here: &Here, new: Written) -> Result<Written> {
        let name = valid_name(&new.name)?;
        let transposition = text(new.transposition);
        if transposition.as_ref().is_some_and(|key| key.chars().count() > KEY) {
            return Err(Refusal::Key.into());
        }
        let aliases = other_names(&name, new.aliases);
        if aliases.len() > ALIASES || aliases.iter().any(|alias| alias.chars().count() > NAME) {
            return Err(Refusal::Aliases.into());
        }
        if !instruments::families(&self.db, here.id).await?.iter().any(|family| family.id == new.family) {
            return Err(Refusal::NoSuchFamily.into());
        }
        Ok(Written { name, transposition, aliases, ..new })
    }

    async fn instrument(&self, here: &Here, id: Uuid) -> Result<Instrument> {
        let all = instruments::list(&self.db, here.id).await?;
        all.into_iter().find(|instrument| instrument.id == id).ok_or(Refusal::UnknownInstrument.into())
    }

    async fn family(&self, here: &Here, id: Uuid) -> Result<InstrumentFamily> {
        let all = instruments::families(&self.db, here.id).await?;
        all.into_iter().find(|family| family.id == id).ok_or(Refusal::UnknownFamily.into())
    }
}

/// Each once, and not the name itself.
fn other_names(name: &str, written: impl IntoIterator<Item = String>) -> Vec<String> {
    let name = name.to_lowercase();
    once_each(written).into_iter().filter(|alias| alias.to_lowercase() != name).collect()
}

fn named(error: notenwart_store::Error) -> Error {
    if is_taken(&error) { Refusal::NameTaken.into() } else { error.into() }
}
