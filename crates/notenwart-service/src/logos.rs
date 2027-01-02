// SPDX-License-Identifier: AGPL-3.0-or-later
//! How the library and its ensembles look: logos, symbols and colours. A library's logo is for everyone in it, an
//! ensemble's for whoever may know of the ensemble.

use notenwart_core::looks::{is_colour, is_symbol, picture};
use notenwart_store::{ensembles, libraries, logos, logos::Logo};
use uuid::Uuid;

use crate::{Caller, EnsembleView, Refusal, Result, Service};

impl Service {
    /// The logo of an ensemble, or without one the library's.
    pub async fn logo(&self, caller: &Caller, ensemble: Option<Uuid>) -> Result<Logo> {
        let here = self.here(caller).await?;
        if let Some(ensemble) = ensemble {
            self.seen(&here, ensemble).await?;
        }
        Ok(logos::find(&self.db, here.id, ensemble).await?.ok_or(Refusal::NoLogo)?)
    }

    /// Sets it, for whoever looks after the ensemble, or for an admin the library's; none removes it.
    pub async fn set_logo(&self, caller: &Caller, ensemble: Option<Uuid>, bytes: Option<&[u8]>) -> Result<()> {
        let here = match ensemble {
            Some(ensemble) => self.managing(caller, ensemble).await?,
            None => self.as_admin(caller).await?,
        };
        match bytes {
            Some(bytes) => {
                let media_type = picture(bytes).ok_or(Refusal::NoPicture)?;
                logos::put(&self.db, here.id, ensemble, media_type, bytes).await?;
            }
            None => logos::remove(&self.db, here.id, ensemble).await?,
        }
        Ok(())
    }

    /// Gives an ensemble a symbol and a colour, for whoever looks after it.
    pub async fn set_look(
        &self,
        caller: &Caller,
        ensemble: Uuid,
        symbol: Option<&str>,
        colour: Option<&str>,
    ) -> Result<EnsembleView> {
        let here = self.managing(caller, ensemble).await?;
        if !symbol.is_none_or(is_symbol) || !colour.is_none_or(is_colour) {
            return Err(Refusal::Look.into());
        }
        ensembles::set_look(&self.db, ensemble, symbol, colour).await?;
        self.seen(&here, ensemble).await
    }

    /// Whether the library shows the pictures people chose for their accounts; for an admin.
    pub async fn show_pictures(&self, caller: &Caller, pictures: bool) -> Result<()> {
        let here = self.as_admin(caller).await?;
        libraries::show_pictures(&self.db, here.id, pictures).await?;
        Ok(())
    }
}
