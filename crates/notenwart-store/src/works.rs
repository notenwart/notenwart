// SPDX-License-Identifier: AGPL-3.0-or-later
//! Works, the PDFs uploaded for them, and the parts made from these.

use notenwart_core::works::Details;
use sqlx::Result;
use uuid::Uuid;

use crate::db::{At, ask};

#[derive(Debug, Clone)]
pub struct Work {
    pub id: Uuid,
    pub details: Details,
    /// As in RFC 3339.
    pub created_at: String,
    pub updated_at: String,
}

/// A work as a list shows it.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Listed {
    pub id: Uuid,
    pub title: String,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub lyricist: Option<String>,
    pub publisher: Option<String>,
    pub instrumentation: Option<String>,
    pub difficulty: Option<i16>,
    pub duration_seconds: Option<i32>,
    #[sqlx(json)]
    pub tags: Vec<String>,
    pub society_number: Option<String>,
    pub archive_location: Option<String>,
    pub updated_at: String,
    pub sources: i64,
    pub parts: i64,
}

impl Listed {
    /// Whether it has a text, in lower case, in anything a list shows as text.
    fn has(&self, text: &str) -> bool {
        let fields = [
            &self.composer,
            &self.arranger,
            &self.publisher,
            &self.lyricist,
            &self.instrumentation,
            &self.society_number,
        ];
        let all = [Some(self.title.clone()), Some(self.tags.join(" "))];
        all.iter().chain(fields).flatten().any(|field| field.to_lowercase().contains(text))
    }
}

/// A PDF as it was uploaded.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Source {
    pub id: Uuid,
    pub work: Uuid,
    pub document: String,
    pub file_name: String,
    pub sha256: Vec<u8>,
    pub pages: i32,
    pub created_at: String,
}

/// Pages of a source, as a document of their own.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Part {
    pub id: Uuid,
    pub work: Uuid,
    pub source: Uuid,
    pub document: String,
    pub label: String,
    pub instrument: Option<Uuid>,
    pub number: Option<i16>,
    #[sqlx(json)]
    pub pages: Vec<i32>,
    /// When its PDF was last made.
    pub updated_at: String,
}

/// What of a part can be chosen.
#[derive(Debug, Clone)]
pub struct Cut {
    pub source: Uuid,
    pub label: String,
    pub instrument: Option<Uuid>,
    pub number: Option<i16>,
    pub pages: Vec<i32>,
}

/// A value written about works before.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Used {
    /// `composer`, `arranger`, `publisher`, `instrumentation` or `tag`.
    pub field: String,
    pub value: String,
}

/// Works by title – with `leader`, only those of the ensembles this account leads; with `text`, those that have
/// it in anything a list shows as text.
pub async fn list(
    db: impl Into<At<'_>>,
    organisation: Uuid,
    text: Option<&str>,
    tag: Option<&str>,
    limit: Option<i64>,
    leader: Option<Uuid>,
) -> Result<Vec<Listed>> {
    let at = db.into();
    let on_device = at.is_on_device();
    // What LIKE takes for more than itself is meant as it is.
    let literal = |text: &str| text.replace('\\', r"\\").replace('%', r"\%").replace('_', r"\_");
    let pattern = text.map(|text| format!("%{}%", literal(text)));
    let mut listed = ask!(
        rows Listed,
        at,
        r#"SELECT w.id, w.title, w.composer, w.arranger, w.lyricist, w.publisher, w.instrumentation, w.difficulty,
                  w.duration_seconds, w.tags, w.society_number, w.archive_location,
                  to_char(w.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!",
                  (SELECT count(*) FROM notenwart.sources s WHERE s.work = w.id) AS "sources!",
                  (SELECT count(*) FROM notenwart.parts p WHERE p.work = w.id) AS "parts!"
           FROM notenwart.works w
           WHERE w.organisation = $1
             -- Upper and lower case of all letters, whatever the locale of the database.
             AND ($2::text IS NULL OR concat_ws(E'\n', w.title, w.composer, w.arranger, w.publisher, w.lyricist,
                  w.instrumentation, w.society_number, array_to_string(w.tags, ' ')) COLLATE pg_c_utf8 ILIKE $2)
             AND ($3::text IS NULL OR w.tags @> ARRAY[$3])
             AND ($5::uuid IS NULL OR EXISTS (
                 SELECT FROM notenwart.ensemble_works e JOIN notenwart.ensemble_members m USING (ensemble)
                 WHERE e.work = w.id AND m.account = $5 AND m.leads))
           ORDER BY lower(w.title), w.created_at LIMIT $4"#
        / r#"SELECT w.id, w.title, w.composer, w.arranger, w.lyricist, w.publisher, w.instrumentation, w.difficulty,
                  w.duration_seconds, w.tags, w.society_number, w.archive_location, w.updated_at,
                  (SELECT count(*) FROM sources s WHERE s.work = w.id) AS sources,
                  (SELECT count(*) FROM parts p WHERE p.work = w.id) AS parts
           FROM works w
           WHERE w.organisation = $1
             AND ($3 IS NULL OR EXISTS (SELECT FROM json_each(w.tags) t WHERE t.value = $3))
             AND ($5 IS NULL OR EXISTS (
                 SELECT FROM ensemble_works e JOIN ensemble_members m USING (ensemble)
                 WHERE e.work = w.id AND m.account = $5 AND m.leads))
           -- SQLite's LIKE knows upper and lower case of ASCII alone: with a text to find, the rest is done below.
           ORDER BY lower(w.title), w.created_at LIMIT CASE WHEN $2 IS NULL THEN coalesce($4, -1) ELSE -1 END"#,
        organisation,
        pattern.as_deref(),
        tag,
        limit,
        leader
    )?;
    if let Some(text) = text.filter(|_| on_device) {
        let text = text.to_lowercase();
        listed.retain(|work| work.has(&text));
        listed.truncate(limit.and_then(|limit| usize::try_from(limit).ok()).unwrap_or(usize::MAX));
    }
    Ok(listed)
}

/// A work as the table has it.
#[derive(sqlx::FromRow)]
struct Row {
    title: String,
    composer: Option<String>,
    arranger: Option<String>,
    lyricist: Option<String>,
    publisher: Option<String>,
    instrumentation: Option<String>,
    difficulty: Option<i16>,
    duration_seconds: Option<i32>,
    source: Option<String>,
    notes: Option<String>,
    #[sqlx(json)]
    tags: Vec<String>,
    society_number: Option<String>,
    archive_location: Option<String>,
    created_at: String,
    updated_at: String,
}

pub async fn find(db: impl Into<At<'_>>, organisation: Uuid, id: Uuid) -> Result<Option<Work>> {
    let found = ask!(
        row Row,
        db,
        r#"SELECT title, composer, arranger, lyricist, publisher, instrumentation, difficulty, duration_seconds, source,
                  notes, tags, society_number, archive_location,
                  to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!",
                  to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!"
           FROM notenwart.works WHERE organisation = $1 AND id = $2"#,
        organisation,
        id
    )?;
    Ok(found.map(|row| Work {
        id,
        details: Details {
            title: row.title,
            composer: row.composer,
            arranger: row.arranger,
            lyricist: row.lyricist,
            publisher: row.publisher,
            instrumentation: row.instrumentation,
            difficulty: row.difficulty,
            duration_seconds: row.duration_seconds,
            source: row.source,
            notes: row.notes,
            tags: row.tags,
            society_number: row.society_number,
            archive_location: row.archive_location,
        },
        created_at: row.created_at,
        updated_at: row.updated_at,
    }))
}

pub async fn insert(db: impl Into<At<'_>>, organisation: Uuid, details: &Details) -> Result<Uuid> {
    ask!(
        only _,
        db,
        "INSERT INTO notenwart.works (organisation, title, composer, arranger, lyricist, publisher, instrumentation,
                                      difficulty, duration_seconds, source, notes, tags, society_number, archive_location)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) RETURNING id",
        organisation,
        details.title,
        details.composer,
        details.arranger,
        details.lyricist,
        details.publisher,
        details.instrumentation,
        details.difficulty,
        details.duration_seconds,
        details.source,
        details.notes,
        &details.tags,
        details.society_number,
        details.archive_location
    )
}

/// Whether there is such a work.
pub async fn update(db: impl Into<At<'_>>, organisation: Uuid, id: Uuid, details: &Details) -> Result<bool> {
    let done = ask!(
        done,
        db,
        "UPDATE notenwart.works SET title = $3, composer = $4, arranger = $5, lyricist = $6, publisher = $7,
                instrumentation = $8, difficulty = $9, duration_seconds = $10, source = $11, notes = $12, tags = $13,
                society_number = $14, archive_location = $15, updated_at = now()
         WHERE organisation = $1 AND id = $2",
        organisation,
        id,
        details.title,
        details.composer,
        details.arranger,
        details.lyricist,
        details.publisher,
        details.instrumentation,
        details.difficulty,
        details.duration_seconds,
        details.source,
        details.notes,
        &details.tags,
        details.society_number,
        details.archive_location
    )?;
    Ok(done > 0)
}

/// Removes a work with everything that hangs on it, but for the documents. Whether there was one.
pub async fn remove(db: impl Into<At<'_>>, organisation: Uuid, id: Uuid) -> Result<bool> {
    let done = ask!(done, db, "DELETE FROM notenwart.works WHERE organisation = $1 AND id = $2", organisation, id)?;
    Ok(done > 0)
}

/// The documents of a work: its sources, parts and recordings.
pub async fn documents(db: impl Into<At<'_>>, work: Uuid) -> Result<Vec<String>> {
    ask!(
        values _,
        db,
        r#"SELECT document AS "document!" FROM notenwart.sources WHERE work = $1
           UNION SELECT document FROM notenwart.parts WHERE work = $1
           UNION SELECT document FROM notenwart.recordings WHERE work = $1"#,
        work
    )
}

/// Values written about works before, for each field the most used first.
pub async fn used(db: impl Into<At<'_>>, organisation: Uuid) -> Result<Vec<Used>> {
    ask!(
        rows Used,
        db,
        r#"SELECT field AS "field!", value AS "value!" FROM (
               SELECT v.field, v.value FROM notenwart.works w, LATERAL (VALUES ('composer', w.composer),
                   ('arranger', w.arranger), ('publisher', w.publisher), ('instrumentation', w.instrumentation))
                   AS v(field, value) WHERE w.organisation = $1
               UNION ALL
               SELECT 'tag', tag FROM notenwart.works, unnest(tags) AS tag WHERE organisation = $1
           ) written
           WHERE value IS NOT NULL GROUP BY field, value ORDER BY field, count(*) DESC, lower(value)"#
        / r#"SELECT field, value FROM (
               SELECT 'composer' AS field, composer AS value, organisation FROM works
               UNION ALL SELECT 'arranger', arranger, organisation FROM works
               UNION ALL SELECT 'publisher', publisher, organisation FROM works
               UNION ALL SELECT 'instrumentation', instrumentation, organisation FROM works
               UNION ALL SELECT 'tag', t.value, organisation FROM works, json_each(works.tags) t
           ) written
           WHERE organisation = $1 AND value IS NOT NULL
           GROUP BY field, value ORDER BY field, count(*) DESC, lower(value)"#,
        organisation
    )
}

/// The PDFs of a work in the order they came.
pub async fn sources(db: impl Into<At<'_>>, work: Uuid) -> Result<Vec<Source>> {
    ask!(
        rows Source,
        db,
        r#"SELECT id, work, document, file_name, sha256, pages,
                  to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!"
           FROM notenwart.sources WHERE work = $1 ORDER BY created_at, file_name"#,
        work
    )
}

pub async fn source(db: impl Into<At<'_>>, organisation: Uuid, id: Uuid) -> Result<Option<Source>> {
    ask!(
        row Source,
        db,
        r#"SELECT s.id, s.work, s.document, s.file_name, s.sha256, s.pages,
                  to_char(s.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "created_at!"
           FROM notenwart.sources s JOIN notenwart.works w ON w.id = s.work
           WHERE w.organisation = $1 AND s.id = $2"#,
        organisation,
        id
    )
}

/// The name under which a work has a file already.
pub async fn uploaded_as(db: impl Into<At<'_>>, work: Uuid, sha256: &[u8]) -> Result<Option<String>> {
    ask!(value _, db, "SELECT file_name FROM notenwart.sources WHERE work = $1 AND sha256 = $2", work, sha256)
}

pub async fn insert_source(
    db: impl Into<At<'_>>,
    work: Uuid,
    document: &str,
    file_name: &str,
    sha256: &[u8],
    pages: i32,
) -> Result<Uuid> {
    ask!(
        only _,
        db,
        "INSERT INTO notenwart.sources (work, document, file_name, sha256, pages) VALUES ($1, $2, $3, $4, $5)
         RETURNING id",
        work,
        document,
        file_name,
        sha256,
        pages
    )
}

/// Removes a source with the parts made from it, but for the documents.
pub async fn remove_source(db: impl Into<At<'_>>, id: Uuid) -> Result<()> {
    ask!(done, db, "DELETE FROM notenwart.sources WHERE id = $1", id)?;
    Ok(())
}

/// The documents of a source: its own and those of its parts.
pub async fn source_documents(db: impl Into<At<'_>>, id: Uuid) -> Result<Vec<String>> {
    ask!(
        values _,
        db,
        r#"SELECT document AS "document!" FROM notenwart.sources WHERE id = $1
           UNION SELECT document FROM notenwart.parts WHERE source = $1"#,
        id
    )
}

/// The parts of a work: those without an instrument first, then in the order of the instruments.
pub async fn parts(db: impl Into<At<'_>>, work: Uuid) -> Result<Vec<Part>> {
    ask!(
        rows Part,
        db,
        r#"SELECT p.id, p.work, p.source, p.document, p.label, p.instrument, p.number, p.pages,
                  to_char(p.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!"
           FROM notenwart.parts p LEFT JOIN notenwart.instruments i ON i.id = p.instrument
                LEFT JOIN notenwart.instrument_families f ON f.id = i.family
           WHERE p.work = $1
           ORDER BY f.sort NULLS FIRST, lower(f.name), i.sort NULLS FIRST, lower(i.name), p.number NULLS FIRST,
                    lower(p.label)"#,
        work
    )
}

pub async fn part(db: impl Into<At<'_>>, organisation: Uuid, id: Uuid) -> Result<Option<Part>> {
    ask!(
        row Part,
        db,
        r#"SELECT p.id, p.work, p.source, p.document, p.label, p.instrument, p.number, p.pages,
                  to_char(p.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"') AS "updated_at!"
           FROM notenwart.parts p JOIN notenwart.works w ON w.id = p.work
           WHERE w.organisation = $1 AND p.id = $2"#,
        organisation,
        id
    )
}

pub async fn insert_part(db: impl Into<At<'_>>, id: Uuid, work: Uuid, document: &str, cut: &Cut) -> Result<()> {
    ask!(
        done,
        db,
        "INSERT INTO notenwart.parts (id, work, source, document, label, instrument, number, pages)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        id,
        work,
        cut.source,
        document,
        cut.label,
        cut.instrument,
        cut.number,
        &cut.pages
    )?;
    Ok(())
}

/// Changes a part; `made` says whether its PDF was made again. Whether it is still there.
pub async fn update_part(db: impl Into<At<'_>>, id: Uuid, cut: &Cut, made: bool) -> Result<bool> {
    let done = ask!(
        done,
        db,
        "UPDATE notenwart.parts SET source = $2, label = $3, instrument = $4, number = $5, pages = $6,
                updated_at = CASE WHEN $7 THEN now() ELSE updated_at END WHERE id = $1",
        id,
        cut.source,
        cut.label,
        cut.instrument,
        cut.number,
        &cut.pages,
        made
    )?;
    Ok(done > 0)
}

pub async fn remove_part(db: impl Into<At<'_>>, id: Uuid) -> Result<()> {
    ask!(done, db, "DELETE FROM notenwart.parts WHERE id = $1", id)?;
    Ok(())
}
