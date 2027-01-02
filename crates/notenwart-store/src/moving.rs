// SPDX-License-Identifier: AGPL-3.0-or-later
//! A whole library as rows that can be written to a file and read into another database: to move it from one device to a
//! server, or back after the device was lost. Only what one person has is in it – who else there is, and what was shown to
//! them, belongs to the server it was on.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Result;
use uuid::Uuid;

use crate::db::{Tx, ask};

/// The rows of a library. A `file` is the SHA-256 of its bytes in hexadecimal; within the tables it is a document of aktujo.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Rows {
    pub families: Vec<Family>,
    pub instruments: Vec<Instrument>,
    pub works: Vec<Work>,
    pub sources: Vec<Source>,
    pub parts: Vec<Part>,
    pub recordings: Vec<Recording>,
    pub ensembles: Vec<Ensemble>,
    pub seats: Vec<Seat>,
    pub plays: Vec<Plays>,
    pub given: Vec<Given>,
    pub programmes: Vec<Programme>,
    pub items: Vec<Item>,
    pub markings: Vec<Marking>,
    pub shared_markings: Vec<SharedMarking>,
    pub loans: Vec<Loan>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Family {
    pub id: Uuid,
    pub name: String,
    pub sort: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Instrument {
    pub id: Uuid,
    pub family: Uuid,
    pub name: String,
    pub transposition: Option<String>,
    #[sqlx(json)]
    pub aliases: Vec<String>,
    pub sort: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Work {
    pub id: Uuid,
    pub title: String,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub lyricist: Option<String>,
    pub publisher: Option<String>,
    pub instrumentation: Option<String>,
    pub difficulty: Option<i16>,
    pub duration_seconds: Option<i32>,
    pub source: Option<String>,
    pub notes: Option<String>,
    #[sqlx(json)]
    pub tags: Vec<String>,
    pub society_number: Option<String>,
    pub archive_location: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Source {
    pub id: Uuid,
    pub work: Uuid,
    pub file: String,
    pub file_name: String,
    pub pages: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Part {
    pub id: Uuid,
    pub work: Uuid,
    pub source: Uuid,
    pub file: String,
    pub label: String,
    pub instrument: Option<Uuid>,
    pub number: Option<i16>,
    #[sqlx(json)]
    pub pages: Vec<i32>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Recording {
    pub id: Uuid,
    pub work: Uuid,
    pub file: String,
    pub title: String,
    pub kind: String,
    pub origin: String,
    pub part: Option<Uuid>,
    pub instrument: Option<Uuid>,
    pub number: Option<i16>,
    pub duration_seconds: Option<f32>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Ensemble {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub symbol: Option<String>,
    pub colour: Option<String>,
    pub created_at: String,
}

/// That the person is in an ensemble.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Seat {
    pub ensemble: Uuid,
    pub leads: bool,
}

/// What the person plays in an ensemble.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Plays {
    pub ensemble: Uuid,
    pub instrument: Uuid,
    pub number: Option<i16>,
}

/// A work an ensemble plays.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Given {
    pub ensemble: Uuid,
    pub work: Uuid,
    pub added_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Programme {
    pub id: Uuid,
    pub ensemble: Uuid,
    pub name: String,
    pub date: Option<String>,
    pub start_time: Option<String>,
    pub venue: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Item {
    pub programme: Uuid,
    pub ensemble: Uuid,
    pub position: i32,
    pub work: Option<Uuid>,
    pub label: Option<String>,
    pub duration_seconds: Option<i32>,
    pub note: Option<String>,
}

/// What the person wrote on a part for themselves.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Marking {
    pub part: Uuid,
    #[sqlx(json)]
    pub pages: Value,
    pub updated_at: String,
}

/// What was written on a part for everyone in an ensemble.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct SharedMarking {
    pub ensemble: Uuid,
    pub part: Uuid,
    #[sqlx(json)]
    pub pages: Value,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Loan {
    pub id: Uuid,
    pub work: Uuid,
    pub item: String,
    pub quantity: i32,
    /// Whether the person borrowed it themselves.
    pub own: bool,
    pub borrower_name: String,
    pub lent_on: String,
    pub due_on: Option<String>,
    pub returned_on: Option<String>,
    pub note: Option<String>,
    pub created_at: String,
}

/// A file the rows name, as it is at aktujo.
#[derive(Debug, Clone)]
pub struct Kept {
    pub document: String,
    pub media_type: String,
}

impl Rows {
    /// Whether all that is named is there, once, and of the same library: what comes from a file could name anything.
    pub fn is_whole(&self) -> bool {
        let Some(families) = ids(self.families.iter().map(|one| one.id)) else { return false };
        let Some(instruments) = ids(self.instruments.iter().map(|one| one.id)) else { return false };
        let Some(works) = ids(self.works.iter().map(|one| one.id)) else { return false };
        let Some(sources) = ids(self.sources.iter().map(|one| (one.id, one.work))) else { return false };
        let Some(parts) = ids(self.parts.iter().map(|one| (one.id, one.work))) else { return false };
        let Some(ensembles) = ids(self.ensembles.iter().map(|one| one.id)) else { return false };
        let Some(seats) = ids(self.seats.iter().map(|one| one.ensemble)) else { return false };
        let Some(given) = ids(self.given.iter().map(|one| (one.ensemble, one.work))) else { return false };
        let Some(programmes) = ids(self.programmes.iter().map(|one| (one.id, one.ensemble))) else { return false };
        let all_parts: HashSet<Uuid> = parts.iter().map(|(id, _)| *id).collect();
        let plays = |instrument: Option<Uuid>| instrument.is_none_or(|id| instruments.contains(&id));
        ids(self.recordings.iter().map(|one| one.id)).is_some()
            && ids(self.loans.iter().map(|one| one.id)).is_some()
            && ids(self.markings.iter().map(|one| one.part)).is_some()
            && ids(self.shared_markings.iter().map(|one| (one.ensemble, one.part))).is_some()
            // Each part is a document of its own, and a file is in a work once.
            && ids(self.parts.iter().map(|one| &one.file)).is_some()
            && ids(self.sources.iter().map(|one| (one.work, &one.file))).is_some()
            && ids(self.recordings.iter().map(|one| (one.work, &one.file))).is_some()
            && self.instruments.iter().all(|one| families.contains(&one.family))
            && self.sources.iter().all(|one| works.contains(&one.work))
            && self.parts.iter().all(|one| sources.contains(&(one.source, one.work)) && plays(one.instrument))
            && self.recordings.iter().all(|one| {
                works.contains(&one.work)
                    && plays(one.instrument)
                    && one.part.is_none_or(|part| parts.contains(&(part, one.work)))
            })
            && seats.is_subset(&ensembles)
            && self.plays.iter().all(|one| seats.contains(&one.ensemble) && instruments.contains(&one.instrument))
            && given.iter().all(|(ensemble, work)| ensembles.contains(ensemble) && works.contains(work))
            && programmes.iter().all(|(_, ensemble)| ensembles.contains(ensemble))
            && self.items.iter().all(|one| {
                programmes.contains(&(one.programme, one.ensemble))
                    && one.work.is_none_or(|work| given.contains(&(one.ensemble, work)))
            })
            && self.markings.iter().all(|one| all_parts.contains(&one.part))
            && self.shared_markings.iter().all(|one| ensembles.contains(&one.ensemble) && all_parts.contains(&one.part))
            && self.loans.iter().all(|one| works.contains(&one.work))
    }
}

/// None if one is there twice.
fn ids<T: std::hash::Hash + Eq>(all: impl Iterator<Item = T>) -> Option<HashSet<T>> {
    let mut ids = HashSet::new();
    let mut all = all;
    all.all(|id| ids.insert(id)).then_some(ids)
}

/// The library of an organisation, as `person` has it; each `file` is the document yet.
pub async fn read(db: &mut Tx, organisation: Uuid, person: Uuid) -> Result<Rows> {
    Ok(Rows {
        families: ask!(
            rows Family,
            &mut *db,
            "SELECT id, name, sort FROM notenwart.instrument_families WHERE organisation = $1 ORDER BY sort, id",
            organisation
        )?,
        instruments: ask!(
            rows Instrument,
            &mut *db,
            "SELECT id, family, name, transposition, aliases, sort FROM notenwart.instruments
             WHERE organisation = $1 ORDER BY sort, id",
            organisation
        )?,
        works: ask!(
            rows Work,
            &mut *db,
            r#"SELECT id, title, composer, arranger, lyricist, publisher, instrumentation, difficulty, duration_seconds,
                      source, notes, tags, society_number, archive_location,
                      to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!",
                      to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!"
               FROM notenwart.works w WHERE organisation = $1 ORDER BY w.created_at, id"#,
            organisation
        )?,
        sources: ask!(
            rows Source,
            &mut *db,
            r#"SELECT s.id, s.work, s.document AS file, s.file_name, s.pages,
                      to_char(s.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!"
               FROM notenwart.sources s JOIN notenwart.works w ON w.id = s.work
               WHERE w.organisation = $1 ORDER BY s.created_at, s.id"#,
            organisation
        )?,
        parts: ask!(
            rows Part,
            &mut *db,
            r#"SELECT p.id, p.work, p.source, p.document AS file, p.label, p.instrument, p.number, p.pages,
                      to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!",
                      to_char(p.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!"
               FROM notenwart.parts p JOIN notenwart.works w ON w.id = p.work
               WHERE w.organisation = $1 ORDER BY p.created_at, p.id"#,
            organisation
        )?,
        recordings: ask!(
            rows Recording,
            &mut *db,
            r#"SELECT r.id, r.work, r.document AS file, r.title, r.kind, r.origin, r.part, r.instrument, r.number,
                      r.duration_seconds,
                      to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!"
               FROM notenwart.recordings r JOIN notenwart.works w ON w.id = r.work
               WHERE w.organisation = $1 ORDER BY r.created_at, r.id"#,
            organisation
        )?,
        ensembles: ask!(
            rows Ensemble,
            &mut *db,
            r#"SELECT id, name, description, symbol, colour,
                      to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!"
               FROM notenwart.ensembles e WHERE organisation = $1 ORDER BY e.created_at, id"#,
            organisation
        )?,
        seats: ask!(
            rows Seat,
            &mut *db,
            "SELECT m.ensemble, m.leads FROM notenwart.ensemble_members m JOIN notenwart.ensembles e ON e.id = m.ensemble
             WHERE e.organisation = $1 AND m.account = $2 ORDER BY m.ensemble",
            organisation,
            person
        )?,
        plays: ask!(
            rows Plays,
            &mut *db,
            "SELECT p.ensemble, p.instrument, p.number
             FROM notenwart.ensemble_member_plays p JOIN notenwart.ensembles e ON e.id = p.ensemble
             WHERE e.organisation = $1 AND p.account = $2 ORDER BY p.ensemble, p.instrument, p.number",
            organisation,
            person
        )?,
        given: ask!(
            rows Given,
            &mut *db,
            r#"SELECT g.ensemble, g.work,
                      to_char(g.added_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "added_at!"
               FROM notenwart.ensemble_works g JOIN notenwart.ensembles e ON e.id = g.ensemble
               WHERE e.organisation = $1 ORDER BY g.added_at, g.ensemble, g.work"#,
            organisation
        )?,
        programmes: ask!(
            rows Programme,
            &mut *db,
            r#"SELECT p.id, p.ensemble, p.name, to_char(p.date, 'YYYY-MM-DD') AS date,
                      to_char(p.start_time, 'HH24:MI') AS start_time, p.venue, p.notes,
                      to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!"
               FROM notenwart.programmes p JOIN notenwart.ensembles e ON e.id = p.ensemble
               WHERE e.organisation = $1 ORDER BY p.created_at, p.id"#,
            organisation
        )?,
        items: ask!(
            rows Item,
            &mut *db,
            "SELECT i.programme, i.ensemble, i.position, i.work, i.label, i.duration_seconds, i.note
             FROM notenwart.programme_items i JOIN notenwart.ensembles e ON e.id = i.ensemble
             WHERE e.organisation = $1 ORDER BY i.programme, i.position",
            organisation
        )?,
        markings: ask!(
            rows Marking,
            &mut *db,
            r#"SELECT a.part, a.pages,
                      to_char(a.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!"
               FROM notenwart.annotations a JOIN notenwart.parts p ON p.id = a.part
                    JOIN notenwart.works w ON w.id = p.work
               WHERE w.organisation = $1 AND a.account = $2 ORDER BY a.part"#,
            organisation,
            person
        )?,
        shared_markings: ask!(
            rows SharedMarking,
            &mut *db,
            r#"SELECT a.ensemble, a.part, a.pages,
                      to_char(a.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!"
               FROM notenwart.shared_annotations a JOIN notenwart.ensembles e ON e.id = a.ensemble
               WHERE e.organisation = $1 ORDER BY a.ensemble, a.part"#,
            organisation
        )?,
        loans: ask!(
            rows Loan,
            db,
            r#"SELECT id, work, item, quantity, borrower IS NOT DISTINCT FROM $2 AS "own!", borrower_name,
                      to_char(lent_on, 'YYYY-MM-DD') AS "lent_on!", to_char(due_on, 'YYYY-MM-DD') AS due_on,
                      to_char(returned_on, 'YYYY-MM-DD') AS returned_on, note,
                      to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!"
               FROM notenwart.loans l WHERE organisation = $1 ORDER BY l.created_at, id"#,
            organisation,
            person
        )?,
    })
}

/// Writes rows that are [whole](Rows::is_whole) into a library without works and ensembles, as what `person` has. Their
/// instruments take the place of those there. `files` has what each `file` became.
pub async fn write(
    db: &mut Tx,
    organisation: Uuid,
    person: Uuid,
    rows: &Rows,
    files: &HashMap<String, Kept>,
) -> Result<()> {
    let kept = |file: &str| files.get(file).ok_or_else(|| sqlx::Error::Decode("a file without a document".into()));
    ask!(done, &mut *db, "DELETE FROM notenwart.instruments WHERE organisation = $1", organisation)?;
    ask!(done, &mut *db, "DELETE FROM notenwart.instrument_families WHERE organisation = $1", organisation)?;
    for one in &rows.families {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.instrument_families (id, organisation, name, sort) VALUES ($1, $2, $3, $4)",
            one.id,
            organisation,
            one.name,
            one.sort
        )?;
    }
    for one in &rows.instruments {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.instruments (id, organisation, family, name, transposition, aliases, sort)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            one.id,
            organisation,
            one.family,
            one.name,
            one.transposition,
            &one.aliases,
            one.sort
        )?;
    }
    for one in &rows.works {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.works (id, organisation, title, composer, arranger, lyricist, publisher, instrumentation,
                 difficulty, duration_seconds, source, notes, tags, society_number, archive_location, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16::text::timestamptz,
                 $17::text::timestamptz)",
            one.id,
            organisation,
            one.title,
            one.composer,
            one.arranger,
            one.lyricist,
            one.publisher,
            one.instrumentation,
            one.difficulty,
            one.duration_seconds,
            one.source,
            one.notes,
            &one.tags,
            one.society_number,
            one.archive_location,
            one.created_at,
            one.updated_at
        )?;
    }
    for one in &rows.sources {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.sources (id, work, document, file_name, sha256, pages, created_at)
             VALUES ($1, $2, $3, $4, decode($5::text, 'hex'), $6, $7::text::timestamptz)"
                / "INSERT INTO sources (id, work, document, file_name, sha256, pages, created_at)
               VALUES ($1, $2, $3, $4, unhex($5), $6, $7)",
            one.id,
            one.work,
            kept(&one.file)?.document,
            one.file_name,
            one.file,
            one.pages,
            one.created_at
        )?;
    }
    for one in &rows.parts {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.parts (id, work, source, document, label, instrument, number, pages, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::text::timestamptz, $10::text::timestamptz)",
            one.id,
            one.work,
            one.source,
            kept(&one.file)?.document,
            one.label,
            one.instrument,
            one.number,
            &one.pages,
            one.created_at,
            one.updated_at
        )?;
    }
    for one in &rows.recordings {
        let kept = kept(&one.file)?;
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.recordings (id, work, document, sha256, media_type, title, kind, origin, part, instrument,
                 number, duration_seconds, created_by, created_at)
             VALUES ($1, $2, $3, decode($4::text, 'hex'), $5, $6, $7, $8, $9, $10, $11, $12, $13, $14::text::timestamptz)"
            / "INSERT INTO recordings (id, work, document, sha256, media_type, title, kind, origin, part, instrument, number,
                   duration_seconds, created_by, created_at)
               VALUES ($1, $2, $3, unhex($4), $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
            one.id,
            one.work,
            kept.document,
            one.file,
            kept.media_type,
            one.title,
            one.kind,
            one.origin,
            one.part,
            one.instrument,
            one.number,
            one.duration_seconds,
            person,
            one.created_at
        )?;
    }
    ensembles(&mut *db, organisation, person, rows).await?;
    for one in &rows.markings {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.annotations (account, part, pages, updated_at) VALUES ($1, $2, $3, $4::text::timestamptz)",
            person,
            one.part,
            one.pages,
            one.updated_at
        )?;
    }
    for one in &rows.shared_markings {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.shared_annotations (ensemble, part, pages, updated_by, updated_at)
             VALUES ($1, $2, $3, $4, $5::text::timestamptz)",
            one.ensemble,
            one.part,
            one.pages,
            person,
            one.updated_at
        )?;
    }
    for one in &rows.loans {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.loans (id, organisation, work, item, quantity, borrower, borrower_name, lent_on, due_on,
                 returned_on, note, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8::text::date, $9::text::date, $10::text::date, $11,
                 $12::text::timestamptz)",
            one.id,
            organisation,
            one.work,
            one.item,
            one.quantity,
            one.own.then_some(person),
            one.borrower_name,
            one.lent_on,
            one.due_on,
            one.returned_on,
            one.note,
            one.created_at
        )?;
    }
    Ok(())
}

async fn ensembles(db: &mut Tx, organisation: Uuid, person: Uuid, rows: &Rows) -> Result<()> {
    for one in &rows.ensembles {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.ensembles (id, organisation, name, description, symbol, colour, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7::text::timestamptz)",
            one.id,
            organisation,
            one.name,
            one.description,
            one.symbol,
            one.colour,
            one.created_at
        )?;
    }
    for one in &rows.seats {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.ensemble_members (ensemble, account, leads) VALUES ($1, $2, $3)",
            one.ensemble,
            person,
            one.leads
        )?;
    }
    for one in &rows.plays {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.ensemble_member_plays (ensemble, account, instrument, number) VALUES ($1, $2, $3, $4)",
            one.ensemble,
            person,
            one.instrument,
            one.number
        )?;
    }
    for one in &rows.given {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.ensemble_works (ensemble, work, added_at) VALUES ($1, $2, $3::text::timestamptz)",
            one.ensemble,
            one.work,
            one.added_at
        )?;
    }
    for one in &rows.programmes {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.programmes (id, ensemble, name, date, start_time, venue, notes, created_at)
             VALUES ($1, $2, $3, $4::text::date, $5::text::time, $6, $7, $8::text::timestamptz)",
            one.id,
            one.ensemble,
            one.name,
            one.date,
            one.start_time,
            one.venue,
            one.notes,
            one.created_at
        )?;
    }
    for one in &rows.items {
        ask!(
            done,
            &mut *db,
            "INSERT INTO notenwart.programme_items (programme, ensemble, position, work, label, duration_seconds, note)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            one.programme,
            one.ensemble,
            one.position,
            one.work,
            one.label,
            one.duration_seconds,
            one.note
        )?;
    }
    Ok(())
}
