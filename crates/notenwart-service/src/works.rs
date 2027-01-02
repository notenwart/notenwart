// SPDX-License-Identifier: AGPL-3.0-or-later
//! Works: finding and describing them, their PDFs, and the parts cut from these.

use aktujo_server::ServerError;
use aktujo_service::{AppError, Sha256Hash};
use notenwart_core::{
    pdf,
    works::{Details, check_number, check_pages, file_name, label},
};
use notenwart_store::{
    instruments, is_gone, is_taken, loans, news, sharing,
    works::{self, Cut, Listed, Part, Source, Work},
};
use uuid::Uuid;

use crate::{Caller, Error, File, Here, Picture, Refusal, Result, Service, Size, documents, parsed, uuid};

/// Which works are asked for.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    /// Anywhere in the title, a name, the instrumentation, a tag or the society's number, whatever its case.
    pub text: Option<String>,
    pub tag: Option<String>,
    /// How many at most.
    pub limit: Option<u32>,
}

/// A work with its files and parts.
#[derive(Debug, Clone)]
pub struct WorkView {
    pub work: Work,
    pub sources: Vec<Source>,
    pub parts: Vec<Part>,
}

/// Values written about works before, the most used first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Suggestions {
    pub composers: Vec<String>,
    pub arrangers: Vec<String>,
    pub publishers: Vec<String>,
    pub instrumentations: Vec<String>,
    pub tags: Vec<String>,
}

impl Service {
    /// The works by title: for the staff all of them, for a leader those of the ensembles they lead.
    pub async fn works(&self, caller: &Caller, filter: Filter) -> Result<Vec<Listed>> {
        let here = self.as_reader(caller).await?;
        let text = filter.text.as_deref().map(str::trim).filter(|text| !text.is_empty());
        let tag = filter.tag.as_deref().filter(|tag| !tag.is_empty());
        let leader = if here.role.is_staff() { None } else { Some(uuid(&caller.account.id)?) };
        Ok(works::list(&self.db, here.id, text, tag, filter.limit.map(i64::from), leader).await?)
    }

    /// What was written before, for the staff: it is who writes about works.
    pub async fn suggestions(&self, caller: &Caller) -> Result<Suggestions> {
        let here = self.as_staff(caller).await?;
        let mut all = Suggestions::default();
        for used in works::used(&self.db, here.id).await? {
            let list = match used.field.as_str() {
                "composer" => &mut all.composers,
                "arranger" => &mut all.arrangers,
                "publisher" => &mut all.publishers,
                "instrumentation" => &mut all.instrumentations,
                _ => &mut all.tags,
            };
            list.push(used.value);
        }
        Ok(all)
    }

    pub async fn work(&self, caller: &Caller, id: Uuid) -> Result<WorkView> {
        let here = self.as_reader(caller).await?;
        let work = works::find(&self.db, here.id, id).await?.ok_or(Refusal::UnknownWork)?;
        if !self.reads_work(&here, id).await? {
            return Err(Refusal::UnknownWork.into());
        }
        let (sources, parts) = (works::sources(&self.db, id).await?, works::parts(&self.db, id).await?);
        Ok(WorkView { work, sources, parts })
    }

    /// Whether whoever asks sees a work of the library in full: with its files and every part.
    pub(crate) async fn reads_work(&self, here: &Here, work: Uuid) -> Result<bool> {
        if !here.role.can_lead() || here.role.is_staff() {
            return Ok(here.role.is_staff());
        }
        Ok(!sharing::led_works(&self.db, uuid(&here.caller.account.id)?, &[work]).await?.is_empty())
    }

    pub async fn add_work(&self, caller: &Caller, details: Details) -> Result<Work> {
        let here = self.as_staff(caller).await?;
        let details = details.clean()?;
        let id = works::insert(&self.db, here.id, &details).await?;
        works::find(&self.db, here.id, id).await?.ok_or(Refusal::UnknownWork.into())
    }

    /// Writes all that is known about a work anew.
    pub async fn change_work(&self, caller: &Caller, id: Uuid, details: Details) -> Result<Work> {
        let here = self.as_staff(caller).await?;
        if !works::update(&self.db, here.id, id, &details.clean()?).await? {
            return Err(Refusal::UnknownWork.into());
        }
        works::find(&self.db, here.id, id).await?.ok_or(Refusal::UnknownWork.into())
    }

    /// Deletes a work with its files and parts; their documents go into the bin of the space.
    pub async fn remove_work(&self, caller: &Caller, id: Uuid) -> Result<()> {
        let here = self.as_staff(caller).await?;
        let _filing = self.filing.0.lock().await;
        let mut tx = self.db.begin().await?;
        let documents = works::documents(&mut tx, id).await?;
        // Or nobody would know any more who has the paper.
        if loans::is_lent(&mut tx, id).await? {
            return Err(Refusal::Lent.into());
        }
        if !works::remove(&mut tx, here.id, id).await? {
            return Err(Refusal::UnknownWork.into());
        }
        let documents = sharing::bin(&mut tx, here.id, &documents).await?;
        tx.commit().await?;
        self.drop_documents(&here, documents).await;
        Ok(())
    }

    /// Refuses whoever may not upload anything for this work, before their file is read.
    pub async fn may_upload(&self, caller: &Caller, work: Uuid) -> Result<()> {
        let here = self.as_staff(caller).await?;
        works::find(&self.db, here.id, work).await?.ok_or(Refusal::UnknownWork)?;
        Ok(())
    }

    /// Adds a PDF to a work; the same file a second time is refused.
    pub async fn upload(&self, caller: &Caller, work: Uuid, name: &str, bytes: Vec<u8>) -> Result<Source> {
        let here = self.as_staff(caller).await?;
        works::find(&self.db, here.id, work).await?.ok_or(Refusal::UnknownWork)?;
        let name = file_name(name);
        let read = self.heavy(move || {
            let pages = pdf::page_count(&bytes)?;
            Ok((Sha256Hash::of(&bytes), i32::try_from(pages).map_err(|_| Error::Broken)?, bytes))
        });
        let (hash, pages, bytes) = read.await?;
        if let Some(there) = works::uploaded_as(&self.db, work, &hash.0).await? {
            return Err(Refusal::UploadedAlready(there).into());
        }
        let document = self.add_document(&here, name.clone(), bytes).await?;
        let _filing = self.filing.0.lock().await;
        self.keep_document(&here, document.clone()).await?;
        let document = document.to_string();
        let id = match works::insert_source(&self.db, work, &document, &name, &hash.0, pages).await {
            Ok(id) => id,
            Err(error) => {
                let unused = sharing::bin(&self.db, here.id, &[document]).await?;
                self.drop_documents(&here, unused).await;
                return Err(match error {
                    error if is_taken(&error) => Refusal::UploadedAlready(name).into(),
                    error if is_gone(&error) => Refusal::UnknownWork.into(),
                    error => error.into(),
                });
            }
        };
        self.share(&here).await;
        works::source(&self.db, here.id, id).await?.ok_or(Refusal::UnknownSource.into())
    }

    /// Deletes a file with the parts cut from it.
    pub async fn remove_source(&self, caller: &Caller, id: Uuid) -> Result<()> {
        let here = self.as_staff(caller).await?;
        let _filing = self.filing.0.lock().await;
        works::source(&self.db, here.id, id).await?.ok_or(Refusal::UnknownSource)?;
        let mut tx = self.db.begin().await?;
        let documents = works::source_documents(&mut tx, id).await?;
        works::remove_source(&mut tx, id).await?;
        let documents = sharing::bin(&mut tx, here.id, &documents).await?;
        tx.commit().await?;
        self.drop_documents(&here, documents).await;
        Ok(())
    }

    /// An uploaded file, if whoever asks sees its work in full.
    async fn seen_source(&self, here: &Here, id: Uuid) -> Result<Source> {
        let source = works::source(&self.db, here.id, id).await?.ok_or(Refusal::UnknownSource)?;
        if self.reads_work(here, source.work).await? { Ok(source) } else { Err(Refusal::UnknownSource.into()) }
    }

    /// A PDF as it was uploaded.
    pub async fn source_file(&self, caller: &Caller, id: Uuid) -> Result<File> {
        let here = self.as_reader(caller).await?;
        let source = self.seen_source(&here, id).await?;
        let bytes = self.read_document(&here, &source.document, Some(hash(&source)?)).await.map_err(not_ready)?;
        Ok(File { name: source.file_name, bytes })
    }

    /// A picture of the page `page` (from 1) of an uploaded PDF.
    pub async fn source_page(&self, caller: &Caller, id: Uuid, page: u32, size: Size) -> Result<Picture> {
        let here = self.as_reader(caller).await?;
        let source = self.seen_source(&here, id).await?;
        let (space, document, hash) = (here.space.clone(), parsed(&source.document)?, hash(&source)?);
        let (caller, pictures, pages) = (here.caller.clone(), self.pictures.clone(), source.pages);
        self.heavy(move || {
            let read = || documents::read(&caller.place, &caller.account, &space, &document, Some(hash));
            pictures.page(hash, read, (page, pages), size)
        })
        .await
        .map_err(not_ready)
    }

    /// Cuts a part from a file of the work.
    pub async fn add_part(&self, caller: &Caller, work: Uuid, cut: Cut) -> Result<Part> {
        let here = self.as_staff(caller).await?;
        let title = works::find(&self.db, here.id, work).await?.ok_or(Refusal::UnknownWork)?.details.title;
        let (cut, source) = self.checked(&here, work, cut).await?;
        let id = Uuid::new_v4();
        let (name, bytes) = self.make(&here, &title, id, &cut, &source).await?;
        let document = self.add_part_document(&here, name, bytes).await?.to_string();
        let by = uuid(&caller.account.id)?;
        let insert = async {
            let mut tx = self.db.begin().await?;
            works::insert_part(&mut tx, id, work, &document, &cut).await?;
            news::part_added(&mut tx, id, by).await?;
            tx.commit().await
        };
        if let Err(error) = insert.await {
            let unused = sharing::bin(&self.db, here.id, &[document]).await?;
            self.drop_documents(&here, unused).await;
            return Err(if is_gone(&error) { Refusal::NoSuchSource.into() } else { error.into() });
        }
        self.share(&here).await;
        works::part(&self.db, here.id, id).await?.ok_or(Refusal::UnknownPart.into())
    }

    /// Changes a part; its PDF is made again if it has other pages.
    pub async fn change_part(&self, caller: &Caller, id: Uuid, cut: Cut) -> Result<Part> {
        let here = self.as_staff(caller).await?;
        let _filing = self.filing.0.lock().await;
        let part = works::part(&self.db, here.id, id).await?.ok_or(Refusal::UnknownPart)?;
        let (cut, source) = self.checked(&here, part.work, cut).await?;
        let other = (part.source, &part.pages) != (cut.source, &cut.pages);
        if other {
            let title = works::find(&self.db, here.id, part.work).await?.ok_or(Refusal::UnknownWork)?.details.title;
            let (name, bytes) = self.make(&here, &title, id, &cut, &source).await?;
            self.add_version(&here, &part.document, name, bytes).await?;
        }
        if !works::update_part(&self.db, id, &cut, other).await? {
            return Err(Refusal::UnknownPart.into());
        }
        self.share(&here).await;
        works::part(&self.db, here.id, id).await?.ok_or(Refusal::UnknownPart.into())
    }

    pub async fn remove_part(&self, caller: &Caller, id: Uuid) -> Result<()> {
        let here = self.as_staff(caller).await?;
        let _filing = self.filing.0.lock().await;
        let part = works::part(&self.db, here.id, id).await?.ok_or(Refusal::UnknownPart)?;
        let mut tx = self.db.begin().await?;
        works::remove_part(&mut tx, id).await?;
        let documents = sharing::bin(&mut tx, here.id, &[part.document]).await?;
        tx.commit().await?;
        self.drop_documents(&here, documents).await;
        Ok(())
    }

    /// The PDF of a part, named after its work and itself, for whoever sees it: the border is drawn here by the tables, as
    /// of now, and once more by aktujo, which shows them the document or does not.
    pub async fn part_file(&self, caller: &Caller, id: Uuid) -> Result<File> {
        let here = self.here(caller).await?;
        let (part, work) = self.seen_part(&here, id).await?;
        let bytes = self.read_document(&here, &part.document, None).await.map_err(not_ready)?;
        Ok(File { name: part_name(&work.details.title, &part.label), bytes })
    }

    /// A part and its work, for whoever sees the part.
    pub async fn part(&self, caller: &Caller, id: Uuid) -> Result<(Part, Work)> {
        let here = self.here(caller).await?;
        self.seen_part(&here, id).await
    }

    /// A part and its work, if whoever asks sees the part as of now; to anyone else there is none.
    pub(crate) async fn seen_part(&self, here: &Here, id: Uuid) -> Result<(Part, Work)> {
        let part = works::part(&self.db, here.id, id).await?.ok_or(Refusal::UnknownPart)?;
        let account = uuid(&here.caller.account.id)?;
        if !here.role.is_staff() && !sharing::sees_part(&self.db, account, here.role.can_lead(), id).await? {
            return Err(Refusal::UnknownPart.into());
        }
        let work = works::find(&self.db, here.id, part.work).await?.ok_or(Refusal::UnknownPart)?;
        Ok((part, work))
    }

    /// A part as it can be written, and the file it is cut from.
    async fn checked(&self, here: &Here, work: Uuid, mut cut: Cut) -> Result<(Cut, Source)> {
        cut.label = label(&cut.label)?;
        check_number(cut.number)?;
        if let Some(instrument) = cut.instrument
            && instruments::count_of(&self.db, here.id, &[instrument]).await? == 0
        {
            return Err(Refusal::NoSuchInstrument.into());
        }
        let source = works::source(&self.db, here.id, cut.source).await?.filter(|source| source.work == work);
        let source = source.ok_or(Refusal::NoSuchSource)?;
        check_pages(&cut.pages, source.pages)?;
        Ok((cut, source))
    }

    /// The PDF of a part and the name of its file.
    async fn make(&self, here: &Here, title: &str, id: Uuid, cut: &Cut, source: &Source) -> Result<(String, Vec<u8>)> {
        let whole = self.read_document(here, &source.document, Some(hash(source)?)).await?;
        let pages: Vec<u32> = cut.pages.iter().filter_map(|&page| u32::try_from(page).ok()).collect();
        let (name, titled) = (part_name(title, &cut.label), format!("{title} – {}", cut.label));
        let bytes = self.heavy(move || Ok(pdf::part(&whole, &pages, &titled, id.into_bytes())?)).await?;
        Ok((name, bytes))
    }

    /// Does what takes a processor and much memory, where one may wait and not too much of it at once.
    pub(crate) async fn heavy<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let _permit = self.drawing.acquire().await.map_err(|_| Error::Broken)?;
        tokio::task::spawn_blocking(work).await?
    }
}

/// What notenwart's tables let someone see and aktujo does not find for them: the job that shows it to them has not run.
pub(crate) fn not_ready(error: Error) -> Error {
    match error {
        Error::Server(ServerError::Workspace(AppError::NotFound(_))) => Refusal::NotReady.into(),
        error => error,
    }
}

pub(crate) fn hash(source: &Source) -> Result<Sha256Hash> {
    source.sha256.as_slice().try_into().map(Sha256Hash).map_err(|_| Error::Broken)
}

pub(crate) fn part_name(title: &str, label: &str) -> String {
    let safe = format!("{title} – {label}").replace(['/', '\\'], "-");
    file_name(&format!("{}.pdf", safe.chars().take(250).collect::<String>()))
}
