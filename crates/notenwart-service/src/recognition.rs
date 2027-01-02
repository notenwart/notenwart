// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reading what PDFs say about themselves: the first page of one, and which parts are in one that has them all. aktujo
//! reads the files – their text, or the page as a picture –, each in a process of its own; `notenwart-core` makes
//! something of the lines; an AI, if the operator connected one, looks at first pages as well. All of it is a suggestion.

use std::sync::{Mutex, PoisonError};

use aktujo_service::{Extraction, Method, NewFile, ReadState, Reader, Workspace, fetching, page_png, read_all};
use notenwart_core::{
    pdf,
    recognition::{Fields, Header, Known, Line, Proposal, group, header, interpret, merge},
};
use notenwart_store::{instruments, works};
use uuid::Uuid;

use crate::{Caller, Here, Refusal, Result, Service, blocking, documents, parsed, works::hash};

/// How many pixels across the picture of a page is that an AI looks at: an A4 sheet at 150 to the inch.
const PICTURE: u32 = 1240;

/// What the first page of a PDF says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recognition {
    /// Where the text came from.
    pub method: Method,
    /// Whether an AI looked at the page as well.
    pub ai: bool,
    pub fields: Fields,
}

impl Service {
    /// What the first page of a PDF says that is in no work yet: for the staff, before an import.
    pub async fn recognise(&self, caller: &Caller, bytes: Vec<u8>) -> Result<Recognition> {
        let here = self.as_staff(caller).await?;
        self.first_page(&here, bytes).await
    }

    /// Refuses whoever may not have anything read, before their file is.
    pub async fn may_recognise(&self, caller: &Caller) -> Result<()> {
        self.as_staff(caller).await.map(drop)
    }

    /// What the first page of an uploaded file says, for the staff.
    pub async fn recognise_source(&self, caller: &Caller, id: Uuid) -> Result<Recognition> {
        let here = self.as_staff(caller).await?;
        let source = works::source(&self.db, here.id, id).await?.ok_or(Refusal::UnknownSource)?;
        let bytes = self.read_document(&here, &source.document, Some(hash(&source)?)).await?;
        self.first_page(&here, bytes).await
    }

    /// The parts in an uploaded file, by what is at the top of its pages, for the staff.
    pub async fn proposals(&self, caller: &Caller, id: Uuid) -> Result<Vec<Proposal>> {
        let here = self.as_staff(caller).await?;
        let source = works::source(&self.db, here.id, id).await?.ok_or(Refusal::UnknownSource)?;
        let known = self.known_instruments(&here).await?;
        let (space, document) = (here.space.clone(), parsed(&source.document)?);
        let text = blocking(&here.caller, move |organisation, account| {
            let seen = documents::seen(organisation, account)?;
            let state = seen().read_state(&space, &document)?;
            match state {
                ReadState::Waiting | ReadState::Reading => Err(Refusal::NotRead.into()),
                // A part that was downloaded and uploaded again: the same file, which nobody was to read until now.
                ReadState::Skipped => {
                    seen().read_again(&space, &document)?;
                    documents::written(organisation);
                    Err(Refusal::NotRead.into())
                }
                ReadState::Failed => Err(Refusal::Unreadable.into()),
                ReadState::Done => Ok(fetching(seen, |workspace| workspace.read_text(&space, &document))?),
            }
        });
        let text = text.await?.ok_or(Refusal::Unreadable)?;
        let mut headers: Vec<Header> = text.pages.iter().map(|page| header(&lines(&page.lines), &known)).collect();
        headers.resize(usize::try_from(source.pages).unwrap_or_default(), Header::None);
        Ok(group(&headers))
    }

    async fn first_page(&self, here: &Here, bytes: Vec<u8>) -> Result<Recognition> {
        let known = self.known_instruments(here).await?;
        let (reader, pictured) = (self.reader.clone(), self.ai.as_ref().is_some_and(|ai| ai.looks()));
        let read = self.heavy(move || {
            // Only this page: a file may have hundreds, and each one that is a picture takes seconds.
            let page = pdf::extract(&bytes, &[1])?;
            let picture = pictured.then(|| {
                let file = aktujo_service::VersionFile::new("", "application/pdf", page.clone());
                page_png(&file, 0, PICTURE)
            });
            Ok((read_apart(&reader, &page)?, picture.transpose()))
        });
        let (text, picture) = read.await?;
        let page = text.pages.into_iter().next();
        let (method, lines) = page.map_or((Method::None, Vec::new()), |page| (page.method, lines(&page.lines)));
        let mut found = Recognition { method, ai: false, fields: interpret(&lines, &known) };
        if let Some(ai) = &self.ai {
            // What an AI does not say, the rules have said: it is no reason to say nothing.
            let picture = picture.unwrap_or_else(|error| {
                tracing::warn!(%error, "the page was not drawn for the AI");
                None
            });
            match ai.read(&lines, picture.as_deref(), &known).await {
                Ok(fields) => {
                    found.fields = merge(found.fields, fields, &known);
                    found.ai = true;
                }
                Err(error) => tracing::warn!(%error, "the AI did not read the page"),
            }
        }
        Ok(found)
    }

    async fn known_instruments(&self, here: &Here) -> Result<Vec<Known>> {
        let all = instruments::list(&self.db, here.id).await?;
        Ok(all.into_iter().map(|one| Known { id: one.id, name: one.name, aliases: one.aliases }).collect())
    }
}

/// The text of a PDF that is no document of a space. aktujo reads documents only, so this is one for as long as it takes, in
/// a space in memory (A12 in RFC 0001).
fn read_apart(reader: &Reader, pdf: &[u8]) -> Result<Extraction> {
    let mut workspace = Workspace::in_memory("notenwart")?;
    let space = workspace.found_space("notenwart")?;
    let file = NewFile { name: "page.pdf", media_type: "application/pdf", bytes: pdf };
    let document = workspace.add_document(&space, file)?.document;
    let workspace = Mutex::new(workspace);
    read_all(&workspace, reader)?;
    let workspace = workspace.into_inner().unwrap_or_else(PoisonError::into_inner);
    Ok(workspace.read_text(&space, &document)?.unwrap_or_default())
}

fn lines(read: &[aktujo_service::Line]) -> Vec<Line> {
    let line = |line: &aktujo_service::Line| {
        let aktujo_service::Line { text, x0, y0, x1, y1 } = line.clone();
        Line { text, x0, y0, x1, y1 }
    };
    read.iter().map(line).collect()
}
