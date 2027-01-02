// SPDX-License-Identifier: AGPL-3.0-or-later
//! The PDFs of works and parts as documents of aktujo, written and read as whoever asks: what aktujo does not show them,
//! they do not get here either.

use std::sync::MutexGuard;

use aktujo_server::Account;
use aktujo_service::{
    Acting, Adding, AppError, Change, DocumentId, NewFile, Sha256Hash, Workspace, add_document_with, add_version_with,
    fetching,
};
use notenwart_store::sharing;

use crate::{
    Caller, Error, Here, Place, Refusal, Result, Service, blocking, parsed,
    sharing::{DAYS, purge, staff_only},
};

pub(crate) const PDF: &str = "application/pdf";

/// The workspace to file something in: as the staff itself; for a leader, whose right to it the tables say, the server
/// does it, as in the space they only read.
fn desk<'a>(
    organisation: &'a Place,
    account: &Account,
    is_staff: bool,
) -> Result<impl Fn() -> Acting<MutexGuard<'a, Workspace>> + use<'a>> {
    let persons = if is_staff { organisation.persons(&account.id)? } else { None };
    Ok(move || Acting::new(organisation.lock(), persons.clone()))
}

/// A PDF to be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Gives the workspace as an account sees it, each time anew: nobody holds it while a file goes to where it is kept.
pub(crate) fn seen<'a>(
    organisation: &'a Place,
    account: &Account,
) -> Result<impl Fn() -> Acting<MutexGuard<'a, Workspace>> + use<'a>> {
    let persons = organisation.persons(&account.id)?;
    Ok(move || Acting::new(organisation.lock(), persons.clone()))
}

impl Service {
    /// Adds an uploaded PDF, shown as the space says: to the staff. The same bytes are in a space once, so it may be a
    /// document that was there – also in the bin, from which [`Self::keep_document`] takes it.
    pub(crate) async fn add_document(&self, here: &Here, name: String, bytes: Vec<u8>) -> Result<DocumentId> {
        self.add(here, name, PDF, bytes, Adding::default()).await
    }

    /// Adds a part cut from a source. Nobody reads it: its text is the source's, which was read. In the space it is found by
    /// its title, which is its work's and its label.
    pub(crate) async fn add_part_document(&self, here: &Here, name: String, bytes: Vec<u8>) -> Result<DocumentId> {
        self.add(here, name, PDF, bytes, Adding { skip_reading: true, ..Adding::default() }).await
    }

    /// Adds a file of any kind.
    pub(crate) async fn add_file(
        &self,
        here: &Here,
        name: String,
        media_type: &'static str,
        bytes: Vec<u8>,
    ) -> Result<DocumentId> {
        self.add(here, name, media_type, bytes, Adding::default()).await
    }

    pub(crate) async fn add(
        &self,
        here: &Here,
        name: String,
        media_type: &'static str,
        bytes: Vec<u8>,
        adding: Adding,
    ) -> Result<DocumentId> {
        let (space, is_staff) = (here.space.clone(), here.role.is_staff());
        blocking(&here.caller, move |organisation, account| {
            let file = NewFile { name: &name, media_type, bytes: &bytes };
            let added = add_document_with(desk(organisation, account, is_staff)?, &space, file, adding)?;
            written(organisation);
            Ok(added.document)
        })
        .await
    }

    /// Makes a file the newest of a document.
    pub(crate) async fn add_version(&self, here: &Here, document: &str, name: String, bytes: Vec<u8>) -> Result<()> {
        let (space, document): (_, DocumentId) = (here.space.clone(), parsed(document)?);
        blocking(&here.caller, move |organisation, account| {
            let file = NewFile { name: &name, media_type: PDF, bytes: &bytes };
            add_version_with(seen(organisation, account)?, &space, &document, file)?;
            written(organisation);
            Ok(())
        })
        .await
    }

    /// Takes a document out of the bin if it is there. While [`Self::filing`] is held.
    pub(crate) async fn keep_document(&self, here: &Here, document: DocumentId) -> Result<()> {
        sharing::unbin(&self.db, &[document.to_string()]).await?;
        let (space, is_staff) = (here.space.clone(), here.role.is_staff());
        blocking(&here.caller, move |organisation, account| {
            let mut workspace = desk(organisation, account, is_staff)?();
            if workspace.document(&space, &document)?.trashed {
                workspace.restore(&space, &document)?;
                drop(workspace);
                written(organisation);
            }
            Ok(())
        })
        .await
    }

    /// Puts documents into the bin that the tables say belong there ([`sharing::bin`]), and shows them to the staff
    /// alone. While [`Self::filing`] is held. What was asked for is done by then: if this fails, the next
    /// [`crate::Upkeep`] makes it good.
    pub(crate) async fn drop_documents(&self, here: &Here, documents: Vec<String>) {
        if !documents.is_empty()
            && let Err(error) = self.try_drop(here, &documents).await
        {
            tracing::error!(%error, ?documents, "documents nothing names any more were not put into the bin");
        }
        self.share(here).await;
    }

    async fn try_drop(&self, here: &Here, documents: &[String]) -> Result<()> {
        let mut unused: Vec<DocumentId> = documents.iter().map(|document| parsed(document)).collect::<Result<_>>()?;
        let (space, staff, is_staff) = (here.space.clone(), staff_only(&here.staff), here.role.is_staff());
        blocking(&here.caller, move |organisation, account| {
            let mut workspace = desk(organisation, account, is_staff)?();
            // One that was purged through aktujo is not there any more.
            unused.retain(|document| workspace.document(&space, document).is_ok());
            let gone =
                |document: DocumentId| [(document.clone(), Change::Audience(staff.clone())), (document, Change::Trash)];
            let changes: Vec<_> = unused.into_iter().flat_map(gone).collect();
            workspace.change(&space, &changes).map_err(|refused| Error::from(refused.error))?;
            drop(workspace);
            organisation.written();
            Ok(())
        })
        .await?;
        sharing::are_binned(&self.db, documents).await?;
        Ok(())
    }

    /// On one device, now and then: puts into the bin what did not get there, and deletes for good what has been in it long
    /// enough. On a server [`crate::Upkeep`] does it.
    pub async fn tidy(&self, caller: &Caller) -> Result<()> {
        let here = match self.here(caller).await {
            Err(Error::Refused(Refusal::NotSetUp)) => return Ok(()),
            here => here?,
        };
        let _filing = self.filing.0.lock().await;
        let left = sharing::to_be_binned(&self.db, here.id).await?;
        if !left.is_empty() {
            self.try_drop(&here, &left).await?;
        }
        for document in sharing::long_binned(&self.db, here.id, DAYS).await? {
            let (space, purged): (_, DocumentId) = (here.space.clone(), parsed(&document)?);
            blocking(caller, move |organisation, _| purge(organisation, &space, &purged)).await?;
            sharing::unbin(&self.db, &[document]).await?;
        }
        Ok(())
    }

    /// The bytes of a document: the version with this hash, or the newest.
    pub(crate) async fn read_document(&self, here: &Here, document: &str, hash: Option<Sha256Hash>) -> Result<Vec<u8>> {
        let (space, document) = (here.space.clone(), parsed(document)?);
        blocking(&here.caller, move |organisation, account| read(organisation, account, &space, &document, hash)).await
    }
}

/// As [`Service::read_document`], where one may wait.
pub(crate) fn read(
    organisation: &Place,
    account: &Account,
    space: &aktujo_service::SpaceId,
    document: &DocumentId,
    hash: Option<Sha256Hash>,
) -> Result<Vec<u8>> {
    let bytes = fetching(seen(organisation, account)?, |workspace| {
        let known = workspace.document(space, document)?;
        let hash = match hash {
            Some(hash) if known.versions.iter().any(|version| version.original.hash == hash) => hash,
            Some(hash) => return Err(AppError::NotFound(format!("no version {hash}"))),
            None => known.current().original.hash,
        };
        workspace.original(&hash)
    })?;
    Ok(bytes)
}

/// After a change to a document: what it wrote is at the relay already, so nothing is asked there about the others.
pub(crate) fn written(organisation: &Place) {
    organisation.written();
    organisation.read();
}
