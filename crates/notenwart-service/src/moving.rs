// SPDX-License-Identifier: AGPL-3.0-or-later
//! Taking a library from one place to another as a file: out of one device into a ZIP, and from there into an empty library
//! on a server or on another device. The ZIP has `notenwart.json` ([`Moved`]) and the files it names. Who reads it in sends
//! the files one by one, each to be there before the rows that name it: so a large library needs no large request, and what
//! broke off goes on where it was. Until the rows are in, the files are on their way into the bin.

use std::{
    collections::{BTreeMap, HashMap},
    io::Write,
};

use aktujo_service::{Adding, Document, DocumentId, Sha256Hash};
use jiff::{Timestamp, tz::TimeZone};
use kernoid_codec::{
    base64::{STANDARD, hex},
    zip::ZipWriter,
};
use notenwart_core::{
    loans,
    looks::{LOGO, is_colour, is_symbol, picture},
    markings::{Pages, clean},
    pdf,
    programmes::{self, is_date},
    recordings::audio,
    works::{check_number, check_pages, file_name, label},
};
use notenwart_store::{
    is_refused, is_taken, libraries, logos,
    moving::{self, Kept, Rows},
    sharing,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    Caller, Error, Here, Refusal, Result, Service, blocking,
    documents::{PDF, seen, written},
    parsed, uuid,
};

/// Which `notenwart.json` this is. Another number for anything an older notenwart would read wrongly.
const FORMAT: u32 = 1;
/// The name of the rows in the ZIP.
const ROWS: &str = "notenwart.json";

/// A library as a file has it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Moved {
    pub format: u32,
    /// The notenwart that wrote it.
    pub version: String,
    /// What it was called.
    pub name: String,
    pub files: Vec<MovedFile>,
    pub logos: Vec<MovedLogo>,
    #[serde(flatten)]
    rows: Rows,
}

/// A file in the ZIP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MovedFile {
    /// In hexadecimal.
    pub sha256: String,
    /// Where it is in the ZIP.
    pub path: String,
    pub name: String,
    pub size: u64,
    /// Whether it is a part that was cut from another file: its text is that one's, and is not read again.
    pub part: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MovedLogo {
    /// None: the library's own.
    pub ensemble: Option<Uuid>,
    /// In Base64.
    pub bytes: String,
}

/// What reading a library in did, or would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedIn {
    /// Whether it was done: not on a trial.
    pub done: bool,
    pub works: usize,
    pub parts: usize,
    pub recordings: usize,
    pub ensembles: usize,
    pub programmes: usize,
    pub loans: usize,
    /// The files that are not here yet, by their SHA-256.
    pub missing: Vec<String>,
}

/// A library that is ready to be written.
#[derive(Debug)]
pub struct MovedOut {
    caller: Caller,
    moved: Moved,
}

impl Service {
    /// The library to take elsewhere, for an admin: everything but the other people. What is changed while it is written is
    /// not in it.
    pub async fn take_out(&self, caller: &Caller) -> Result<MovedOut> {
        let here = self.as_admin(caller).await?;
        let person = uuid(&caller.account.id)?;
        // While no part is cut anew: its row and its newest version belong together.
        let _filing = self.filing.0.lock().await;
        let mut tx = self.db.begin().await?;
        let rows = moving::read(&mut tx, here.id, person).await?;
        let mut logos = Vec::new();
        for ensemble in std::iter::once(None).chain(rows.ensembles.iter().map(|one| Some(one.id))) {
            if let Some(logo) = logos::find(&mut tx, here.id, ensemble).await? {
                logos.push(MovedLogo { ensemble, bytes: STANDARD.encode(&logo.bytes) });
            }
        }
        drop(tx);
        let name = self.status(caller).await?.library.map(|library| library.name).unwrap_or_default();
        let space = here.space.clone();
        let moved = blocking(caller, move |place, account| {
            let workspace = seen(place, account)?();
            let mut files = BTreeMap::new();
            let mut file = |document: &mut String, part: bool| -> Result<()> {
                let original = workspace.document(&space, &parsed(document)?)?.current().original.clone();
                let sha256 = hex::encode(original.hash.0);
                *document = sha256.clone();
                let (name, size) = (original.name, original.size);
                let path = format!("files/{sha256}{}", ending(&name));
                files.entry(sha256.clone()).or_insert(MovedFile { sha256, path, name, size, part });
                Ok(())
            };
            let mut rows = rows;
            rows.sources.iter_mut().try_for_each(|one| file(&mut one.file, false))?;
            rows.recordings.iter_mut().try_for_each(|one| file(&mut one.file, false))?;
            rows.parts.iter_mut().try_for_each(|one| file(&mut one.file, true))?;
            let files = files.into_values().collect();
            Ok(Moved { format: FORMAT, version: env!("CARGO_PKG_VERSION").into(), name, files, logos, rows })
        });
        Ok(MovedOut { caller: caller.clone(), moved: moved.await? })
    }

    /// Refuses whoever may not read a library in, before their file is read.
    pub async fn may_take_in(&self, caller: &Caller) -> Result<()> {
        self.emptied(caller).await.map(drop)
    }

    /// Takes a file of a library that is to be read in, for an admin of an empty one.
    pub async fn take_file(&self, caller: &Caller, sha256: &str, name: &str, part: bool, bytes: Vec<u8>) -> Result<()> {
        let here = self.emptied(caller).await?;
        let name = file_name(name);
        let sha256 = sha256.to_owned();
        let read = self.heavy(move || {
            if hex::encode(Sha256Hash::of(&bytes).0) != sha256 {
                return Err(Refusal::Damaged.into());
            }
            let media_type = match audio(&bytes, &name) {
                Some((media_type, _)) => media_type,
                None => pdf::page_count(&bytes).map(|_| PDF)?,
            };
            Ok((media_type, name, bytes))
        });
        let (media_type, name, bytes) = read.await?;
        let adding = Adding { skip_reading: part, ..Adding::default() };
        let document = self.add(&here, name, media_type, bytes, adding).await?;
        let _filing = self.filing.0.lock().await;
        sharing::bin(&self.db, here.id, &[document.to_string()]).await?;
        Ok(())
    }

    /// Reads a library in, all or nothing, for an admin of an empty one; they are the person it was of. With `trial`, only
    /// says what it would do. The files have to be there ([`take_file`](Self::take_file)).
    pub async fn take_in(&self, caller: &Caller, mut moved: Moved, trial: bool) -> Result<MovedIn> {
        let here = self.emptied(caller).await?;
        if moved.format != FORMAT {
            return Err(Refusal::OtherFormat.into());
        }
        let logos = tidied(&mut moved).ok_or(Refusal::NoLibrary)?;
        let rows = moved.rows;
        let _filing = self.filing.0.lock().await;
        let (mut kept, missing) = self.there(&here, &rows).await?;
        let counted = MovedIn {
            done: !trial,
            works: rows.works.len(),
            parts: rows.parts.len(),
            recordings: rows.recordings.len(),
            ensembles: rows.ensembles.len(),
            programmes: rows.programmes.len(),
            loans: rows.loans.len(),
            missing,
        };
        if trial {
            // As if they were there: everything else is tried as it will be.
            let stand_in = |sha256: &String| Kept { document: sha256.clone(), media_type: "audio/wav".into() };
            kept.extend(counted.missing.iter().map(|sha256| (sha256.clone(), stand_in(sha256))));
        } else if !counted.missing.is_empty() {
            return Err(Refusal::FilesMissing.into());
        }
        let documents: Vec<String> = kept.values().map(|kept| kept.document.clone()).collect();
        if !trial {
            // If this breaks off, they go into the bin after all.
            sharing::bin(&self.db, here.id, &documents).await?;
            self.out_of_the_bin(&here, &documents).await?;
        }
        let person = uuid(&caller.account.id)?;
        let mut tx = self.db.begin().await?;
        let written = async {
            moving::write(&mut tx, here.id, person, &rows, &kept).await?;
            for (ensemble, media_type, bytes) in &logos {
                // The library's own stays if it has one.
                if ensemble.is_some() || here.logo.is_none() {
                    logos::put(&mut tx, here.id, *ensemble, media_type, bytes).await?;
                }
            }
            sharing::unbin(&mut tx, &documents).await
        };
        written.await.map_err(|error| match error {
            error if is_taken(&error) => Refusal::HereAlready.into(),
            error if is_refused(&error) => Refusal::NoLibrary.into(),
            error => Error::from(error),
        })?;
        if !trial {
            tx.commit().await?;
            self.share(&here).await;
        }
        Ok(counted)
    }

    /// The library of an admin, if there is nothing in it yet.
    async fn emptied(&self, caller: &Caller) -> Result<Here> {
        let here = self.as_admin(caller).await?;
        let holds = libraries::holds(&self.db, here.id).await?;
        if holds.works + holds.ensembles > 0 {
            return Err(Refusal::NotEmpty.into());
        }
        Ok(here)
    }

    /// The documents of the files the rows name, and which there are none of.
    async fn there(&self, here: &Here, rows: &Rows) -> Result<(HashMap<String, Kept>, Vec<String>)> {
        let space = here.space.clone();
        let there = blocking(&here.caller, move |place, account| {
            let workspace = seen(place, account)?();
            let all = [workspace.documents(&space)?, workspace.trashed(&space)?];
            let kept = |document: &&Document| {
                let original = &document.current().original;
                let kept = Kept { document: document.id.to_string(), media_type: original.media_type.clone() };
                (hex::encode(original.hash.0), kept)
            };
            Ok(all.iter().flatten().map(kept).collect::<HashMap<_, _>>())
        });
        let mut there = there.await?;
        let pdfs = rows.sources.iter().map(|one| &one.file).chain(rows.parts.iter().map(|one| &one.file));
        let heard = rows.recordings.iter().map(|one| &one.file);
        let wanted = pdfs.map(|file| (file, true)).chain(heard.map(|file| (file, false)));
        let (mut kept, mut missing) = (HashMap::new(), Vec::new());
        for (file, is_pdf) in wanted {
            if kept.contains_key(file) || missing.contains(file) {
                continue;
            }
            match there.remove(file) {
                // What it is was seen when it came; the rows cannot make it something else.
                Some(one) if (one.media_type == PDF) == is_pdf => drop(kept.insert(file.clone(), one)),
                Some(_) => return Err(Refusal::NoLibrary.into()),
                None => missing.push(file.clone()),
            }
        }
        Ok((kept, missing))
    }

    async fn out_of_the_bin(&self, here: &Here, documents: &[String]) -> Result<()> {
        let documents = documents.iter().map(|document| parsed(document)).collect::<Result<Vec<DocumentId>>>()?;
        let space = here.space.clone();
        blocking(&here.caller, move |place, account| {
            let mut workspace = seen(place, account)?();
            for document in documents {
                if workspace.document(&space, &document)?.trashed {
                    workspace.restore(&space, &document)?;
                }
            }
            drop(workspace);
            written(place);
            Ok(())
        })
        .await
    }
}

impl MovedOut {
    /// What the library is called.
    pub fn name(&self) -> &str {
        &self.moved.name
    }

    /// Writes the ZIP. Takes as long as reading every file does: where one may wait.
    pub fn write(&self, out: impl Write) -> Result<()> {
        let mut zip = ZipWriter::new(out, Timestamp::now());
        let rows = serde_json::to_vec_pretty(&self.moved).map_err(|_| Error::Broken)?;
        zip.add(ROWS, &rows)?;
        let look = seen(&self.caller.place, &self.caller.account)?;
        for file in &self.moved.files {
            let hash = self::hash(&file.sha256).ok_or(Error::Broken)?;
            let bytes = look().original(&hash)?;
            zip.add(&file.path, &bytes)?;
        }
        zip.finish()?.flush()?;
        Ok(())
    }
}

type ReadLogo = (Option<Uuid>, &'static str, Vec<u8>);

/// Checks what the tables do not: a file may come from anyone. Returns its logos; None if this is no library notenwart
/// wrote.
fn tidied(moved: &mut Moved) -> Option<Vec<ReadLogo>> {
    let rows = &mut moved.rows;
    if !rows.is_whole() {
        return None;
    }
    let times = rows.works.iter_mut().flat_map(|one| [&mut one.created_at, &mut one.updated_at]);
    let times = times.chain(rows.sources.iter_mut().map(|one| &mut one.created_at));
    let times = times.chain(rows.parts.iter_mut().flat_map(|one| [&mut one.created_at, &mut one.updated_at]));
    let times = times.chain(rows.recordings.iter_mut().map(|one| &mut one.created_at));
    let times = times.chain(rows.ensembles.iter_mut().map(|one| &mut one.created_at));
    let times = times.chain(rows.given.iter_mut().map(|one| &mut one.added_at));
    let times = times.chain(rows.programmes.iter_mut().map(|one| &mut one.created_at));
    let times = times.chain(rows.markings.iter_mut().map(|one| &mut one.updated_at));
    let times = times.chain(rows.shared_markings.iter_mut().map(|one| &mut one.updated_at));
    for time in times.chain(rows.loans.iter_mut().map(|one| &mut one.created_at)) {
        *time = moment(time)?;
    }
    let files = rows.sources.iter().map(|one| &one.file).chain(rows.parts.iter().map(|one| &one.file));
    if !files.chain(rows.recordings.iter().map(|one| &one.file)).all(|file| hash(file).is_some()) {
        return None;
    }
    let lengths: HashMap<Uuid, i32> = rows.sources.iter().map(|one| (one.id, one.pages)).collect();
    let mut pages = HashMap::new();
    for part in &rows.parts {
        label(&part.label).ok()?;
        check_number(part.number).ok()?;
        check_pages(&part.pages, *lengths.get(&part.source)?).ok()?;
        pages.insert(part.id, i32::try_from(part.pages.len()).ok()?);
    }
    let own = rows.markings.iter_mut().map(|one| (one.part, &mut one.pages));
    for (part, written) in own.chain(rows.shared_markings.iter_mut().map(|one| (one.part, &mut one.pages))) {
        let read: Pages = serde_json::from_value(std::mem::take(written)).ok()?;
        *written = serde_json::to_value(clean(read, *pages.get(&part)?)?).unwrap_or(Value::Null);
    }
    for one in &rows.programmes {
        let (name, notes) = (one.name.clone(), one.notes.clone());
        let (date, start_time, venue) = (one.date.clone(), one.start_time.clone(), one.venue.clone());
        programmes::Details { name, date, start_time, venue, notes }.clean().ok()?;
    }
    for one in &rows.loans {
        let (item, quantity, note) = (one.item.clone(), one.quantity, one.note.clone());
        let (borrower_name, lent_on) = (Some(one.borrower_name.clone()), Some(one.lent_on.clone()));
        let (due_on, returned_on) = (one.due_on.clone(), one.returned_on.clone());
        is_date(&one.lent_on).then_some(())?;
        loans::Details { item, quantity, borrower: None, borrower_name, lent_on, due_on, returned_on, note }
            .clean()
            .ok()?;
    }
    let looks = |one: &moving::Ensemble| {
        one.symbol.as_deref().is_none_or(is_symbol) && one.colour.as_deref().is_none_or(is_colour)
    };
    if !rows.ensembles.iter().all(looks) {
        return None;
    }
    let mut logos = Vec::new();
    for logo in &moved.logos {
        let bytes = STANDARD.decode(&logo.bytes).ok().filter(|bytes| bytes.len() <= LOGO)?;
        logo.ensemble.is_none_or(|id| rows.ensembles.iter().any(|one| one.id == id)).then_some(())?;
        logos.push((logo.ensemble, picture(&bytes)?, bytes));
    }
    Some(logos)
}

/// A moment as the tables write it, whatever its zone was.
fn moment(written: &str) -> Option<String> {
    let moment: Timestamp = written.parse().ok()?;
    Some(moment.to_zoned_datetime(TimeZone::UTC).strftime("%Y-%m-%dT%H:%M:%S%.6fZ").to_string())
}

/// A SHA-256 as a file has it, in lower case.
fn hash(written: &str) -> Option<Sha256Hash> {
    let mut hash = [0; 32];
    hex::decode_to_slice(written, &mut hash).ok()?;
    (hex::encode(hash) == written).then_some(Sha256Hash(hash))
}

/// The ending of a name with its dot, if it is a plain one.
fn ending(name: &str) -> String {
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    let is_plain = (1..=5).contains(&ending.len()) && ending.bytes().all(|byte| byte.is_ascii_alphanumeric());
    if is_plain { format!(".{}", ending.to_lowercase()) } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_file_is_called() {
        assert_eq!([ending("Alle.PDF"), ending("a"), ending("a.b/../c"), ending("a.")], [".pdf", "", "", ""]);
    }

    #[test]
    fn a_hash_in_hexadecimal() {
        let of = Sha256Hash::of(b"a");
        assert_eq!(hash(&hex::encode(of.0)).map(|hash| hash.0), Some(of.0));
        for wrong in ["", "ab", &"g".repeat(64), &"A".repeat(64)] {
            assert!(hash(wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn a_moment_as_the_tables_have_it() {
        assert_eq!(moment("2027-01-02T03:04:05.1+01:00").as_deref(), Some("2027-01-02T02:04:05.100000Z"));
        assert_eq!(moment("yesterday"), None);
    }
}
