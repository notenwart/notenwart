// SPDX-License-Identifier: AGPL-3.0-or-later
//! Writing on parts: everyone for themselves, whoever leads an ensemble also for all who play the part there. Whoever
//! does not see a part any more sees nothing written on it either; what they wrote comes back with it.

use std::collections::BTreeMap;

use notenwart_core::{
    markings::{Pages, clean, draw},
    pdf,
};
use notenwart_store::{
    markings::{self, Marked},
    news,
};
use uuid::Uuid;

use crate::{Caller, Error, File, Here, Refusal, Result, Service, uuid};

/// What is written on a part for one circle of people.
#[derive(Debug, Clone)]
pub struct Layer {
    /// The ensemble whose players see it, with its name; none for one's own.
    pub ensemble: Option<(Uuid, String)>,
    /// Whether whoever asks may change it.
    pub edits: bool,
    pub pages: Pages,
    /// None as long as nobody wrote anything.
    pub updated_at: Option<String>,
}

impl Service {
    /// What whoever asks sees written on a part: their own first, then for each ensemble they see the part through.
    pub async fn markings(&self, caller: &Caller, part: Uuid) -> Result<Vec<Layer>> {
        let here = self.here(caller).await?;
        let (part, _) = self.seen_part(&here, part).await?;
        self.layers(&here, part.id, count(&part.pages)).await
    }

    /// Writes on a part, for oneself or for an ensemble; `since` is what [`Layer::updated_at`] was. If it is not that any
    /// more, nothing is written.
    pub async fn write(
        &self,
        caller: &Caller,
        part: Uuid,
        ensemble: Option<Uuid>,
        pages: Pages,
        since: Option<&str>,
    ) -> Result<Layer> {
        let here = self.here(caller).await?;
        let (part, _) = self.seen_part(&here, part).await?;
        let layers = self.layers(&here, part.id, count(&part.pages)).await?;
        let same = |layer: &Layer| layer.ensemble.as_ref().map(|(id, _)| *id) == ensemble;
        let layer = layers.into_iter().find(same).ok_or(Refusal::UnknownEnsemble)?;
        if !layer.edits {
            return Err(Refusal::NeedsLeading.into());
        }
        let pages = clean(pages, count(&part.pages)).ok_or(Refusal::Markings)?;
        let (json, me) = (serde_json::to_value(&pages).map_err(|_| Error::Broken)?, uuid(&caller.account.id)?);
        let written = match ensemble {
            Some(ensemble) => {
                let mut tx = self.db.begin().await?;
                let written = markings::write_shared(&mut tx, ensemble, part.id, me, &json, since).await?;
                // Rubbed out altogether is nothing to look at.
                if written.is_some() && !pages.is_empty() {
                    news::marked(&mut tx, ensemble, part.id, me).await?;
                }
                tx.commit().await?;
                written
            }
            None => markings::write_own(&self.db, me, part.id, &json, since).await?,
        };
        Ok(Layer { pages, updated_at: Some(written.ok_or(Refusal::Changed)?), ..layer })
    }

    /// The PDF of a part with what is written on it, for printing: as in the viewer the shared beneath one's own.
    pub async fn marked_file(&self, caller: &Caller, part: Uuid, own: bool, shared: bool) -> Result<File> {
        let here = self.here(caller).await?;
        let (seen, _) = self.seen_part(&here, part).await?;
        let layers = self.layers(&here, part, count(&seen.pages)).await?;
        let file = self.part_file(caller, part).await?;
        let mut marks = BTreeMap::new();
        for layer in layers.iter().rev().filter(|layer| if layer.ensemble.is_some() { shared } else { own }) {
            draw(&layer.pages, &mut marks);
        }
        let bytes = self.heavy(move || Ok(pdf::stamp(&file.bytes, &marks)?)).await?;
        Ok(File { name: file.name, bytes })
    }

    async fn layers(&self, here: &Here, part: Uuid, count: i32) -> Result<Vec<Layer>> {
        let me = uuid(&here.caller.account.id)?;
        let own = markings::own(&self.db, me, part).await?;
        let mut layers = vec![layer(None, true, own, count)?];
        for shared in markings::shared(&self.db, me, here.role.is_staff(), here.role.can_lead(), part).await? {
            layers.push(layer(Some((shared.ensemble, shared.name)), shared.edits, shared.marked, count)?);
        }
        Ok(layers)
    }
}

fn layer(ensemble: Option<(Uuid, String)>, edits: bool, marked: Option<Marked>, count: i32) -> Result<Layer> {
    let Some(Marked { pages, updated_at }) = marked else {
        return Ok(Layer { ensemble, edits, pages: Pages::new(), updated_at: None });
    };
    let pages: Pages = serde_json::from_value(pages).map_err(|_| Error::Broken)?;
    Ok(Layer { ensemble, edits, pages: clean(pages, count).ok_or(Error::Broken)?, updated_at: Some(updated_at) })
}

fn count(pages: &[i32]) -> i32 {
    i32::try_from(pages.len()).unwrap_or(i32::MAX)
}
