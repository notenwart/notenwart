// SPDX-License-Identifier: AGPL-3.0-or-later
//! Recordings of works: whoever sees a part of a work hears them; the staff and whoever leads an ensemble that plays the
//! work add them.

use std::ops::Range;

use aktujo_service::{Sha256Hash, fetching};
use notenwart_core::recordings::{Details, Wanted, audio};
use notenwart_store::{
    instruments, is_gone, is_taken,
    recordings::{self, New, Recording},
    sharing, works,
};
use uuid::Uuid;

use crate::{Caller, Here, Refusal, Result, Service, blocking, documents, parsed, uuid, works::not_ready};

/// A recording to be sent, or some of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub name: String,
    pub media_type: String,
    /// Of the whole file.
    pub size: u64,
    /// Which bytes these are, if not all.
    pub range: Option<Range<u64>>,
    pub bytes: Vec<u8>,
}

impl Service {
    pub async fn recordings(&self, caller: &Caller, work: Uuid) -> Result<Vec<Recording>> {
        let here = self.here(caller).await?;
        if !self.hears(&here, work).await? {
            return Err(Refusal::UnknownWork.into());
        }
        Ok(recordings::list(&self.db, work).await?)
    }

    /// Whether whoever asks hears the recordings of a work.
    async fn hears(&self, here: &Here, work: Uuid) -> Result<bool> {
        if works::find(&self.db, here.id, work).await?.is_none() {
            return Ok(false);
        }
        let account = uuid(&here.caller.account.id)?;
        Ok(self.reads_work(here, work).await?
            || sharing::sees_work(&self.db, account, here.role.can_lead(), work).await?)
    }

    /// Refuses whoever may not add recordings to a work, before their file is read.
    pub async fn may_record(&self, caller: &Caller, work: Uuid) -> Result<()> {
        self.recording(caller, work).await.map(drop)
    }

    /// Whoever looks after the recordings of a work.
    async fn recording(&self, caller: &Caller, work: Uuid) -> Result<Here> {
        let here = self.as_reader(caller).await?;
        let known = works::find(&self.db, here.id, work).await?.is_some();
        if known && self.reads_work(&here, work).await? { Ok(here) } else { Err(Refusal::UnknownWork.into()) }
    }

    /// Adds a recording; the same file a second time is refused.
    pub async fn add_recording(
        &self,
        caller: &Caller,
        work: Uuid,
        name: &str,
        details: Details,
        bytes: Vec<u8>,
    ) -> Result<Recording> {
        let here = self.recording(caller, work).await?;
        let details = self.described(&here, work, details).await?;
        let (media_type, ending) = audio(&bytes, name).ok_or(Refusal::NotAudio)?;
        let hash = Sha256Hash::of(&bytes);
        if let Some(there) = recordings::known_as(&self.db, work, &hash.0).await? {
            return Err(Refusal::UploadedAlready(there).into());
        }
        let document = self.add_file(&here, file_name(&details.title, ending), media_type, bytes).await?;
        let _filing = self.filing.0.lock().await;
        self.keep_document(&here, document.clone()).await?;
        let document = document.to_string();
        let new = New { work, document: &document, media_type, sha256: &hash.0, by: uuid(&here.caller.account.id)? };
        let id = match recordings::insert(&self.db, new, &details).await {
            Ok(id) => id,
            Err(error) => {
                let unused = sharing::bin(&self.db, here.id, &[document]).await?;
                self.drop_documents(&here, unused).await;
                return Err(match error {
                    error if is_taken(&error) => Refusal::UploadedAlready(details.title).into(),
                    error if is_gone(&error) => Refusal::UnknownWork.into(),
                    error => error.into(),
                });
            }
        };
        self.share(&here).await;
        recordings::find(&self.db, here.id, id).await?.ok_or(Refusal::UnknownRecording.into())
    }

    /// Writes all that is known about a recording anew.
    pub async fn change_recording(&self, caller: &Caller, id: Uuid, details: Details) -> Result<Recording> {
        let (here, recording) = self.looked_after(caller, id).await?;
        let details = self.described(&here, recording.work, details).await?;
        if !recordings::update(&self.db, id, &details).await? {
            return Err(Refusal::UnknownRecording.into());
        }
        recordings::find(&self.db, here.id, id).await?.ok_or(Refusal::UnknownRecording.into())
    }

    pub async fn remove_recording(&self, caller: &Caller, id: Uuid) -> Result<()> {
        let (here, recording) = self.looked_after(caller, id).await?;
        let _filing = self.filing.0.lock().await;
        let mut tx = self.db.begin().await?;
        recordings::remove(&mut tx, id).await?;
        let documents = sharing::bin(&mut tx, here.id, &[recording.document]).await?;
        tx.commit().await?;
        self.drop_documents(&here, documents).await;
        Ok(())
    }

    /// The file of a recording, or the bytes of it that are asked for. As with parts, the tables say who gets it, and
    /// aktujo once more.
    pub async fn recording_file(&self, caller: &Caller, id: Uuid, wanted: Option<Wanted>) -> Result<Heard> {
        let here = self.here(caller).await?;
        let recording = recordings::find(&self.db, here.id, id).await?.ok_or(Refusal::UnknownRecording)?;
        if !self.hears(&here, recording.work).await? {
            return Err(Refusal::UnknownRecording.into());
        }
        let (space, document) = (here.space.clone(), parsed(&recording.document)?);
        let read = blocking(&here.caller, move |organisation, account| {
            fetching(documents::seen(organisation, account)?, |workspace| -> Result<_> {
                let original = workspace.document(&space, &document)?.current().original.clone();
                let Some(wanted) = wanted else {
                    return Ok((original.size, None, workspace.original(&original.hash)?, original.name));
                };
                let range = wanted.within(original.size).ok_or(Refusal::Beyond)?;
                let bytes = workspace.original_range(&original, range.clone())?;
                Ok((original.size, Some(range), bytes, original.name))
            })
        });
        let (size, range, bytes, name) = read.await.map_err(not_ready)?;
        let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
        let name = file_name(&recording.details.title, ending);
        Ok(Heard { name, media_type: recording.media_type, size, range, bytes })
    }

    /// A recording whoever asks looks after; whoever only hears it is told so.
    async fn looked_after(&self, caller: &Caller, id: Uuid) -> Result<(Here, Recording)> {
        let here = self.here(caller).await?;
        let recording = recordings::find(&self.db, here.id, id).await?.ok_or(Refusal::UnknownRecording)?;
        if self.reads_work(&here, recording.work).await? {
            return Ok((here, recording));
        }
        let hears = self.hears(&here, recording.work).await?;
        Err(if hears { Refusal::NeedsLeading } else { Refusal::UnknownRecording }.into())
    }

    /// The details tidied, if what they name is there.
    async fn described(&self, here: &Here, work: Uuid, details: Details) -> Result<Details> {
        let details = details.clean().ok_or(Refusal::Label)?;
        if let Some(part) = details.part
            && works::part(&self.db, here.id, part).await?.is_none_or(|part| part.work != work)
        {
            return Err(Refusal::UnknownPart.into());
        }
        if let Some(instrument) = details.instrument
            && instruments::count_of(&self.db, here.id, &[instrument]).await? == 0
        {
            return Err(Refusal::NoSuchInstrument.into());
        }
        Ok(details)
    }
}

fn file_name(title: &str, ending: &str) -> String {
    format!("{}.{ending}", notenwart_core::works::file_name(&title.replace(['/', '\\'], "-")))
}
