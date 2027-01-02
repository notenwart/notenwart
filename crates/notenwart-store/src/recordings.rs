// SPDX-License-Identifier: AGPL-3.0-or-later
//! Recordings of works.

use notenwart_core::recordings::{Details, Kind, Origin};
use sqlx::Result;
use uuid::Uuid;

use crate::db::{At, ask};

#[derive(Debug, Clone)]
pub struct Recording {
    pub id: Uuid,
    pub work: Uuid,
    pub document: String,
    pub media_type: String,
    pub details: Details,
}

/// What is there of a new one besides its details.
#[derive(Debug, Clone)]
pub struct New<'a> {
    pub work: Uuid,
    pub document: &'a str,
    pub media_type: &'a str,
    pub sha256: &'a [u8],
    pub by: Uuid,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    work: Uuid,
    document: String,
    media_type: String,
    title: String,
    kind: String,
    origin: String,
    part: Option<Uuid>,
    instrument: Option<Uuid>,
    number: Option<i16>,
    duration_seconds: Option<f32>,
}

impl From<Row> for Recording {
    fn from(row: Row) -> Self {
        let Row { id, work, document, media_type, title, part, instrument, number, duration_seconds, .. } = row;
        // The table takes no others.
        let kind = Kind::of_id(&row.kind).unwrap_or(Kind::Full);
        let origin = Origin::of_id(&row.origin).unwrap_or(Origin::Recorded);
        let details = Details { title, kind, origin, part, instrument, number, duration_seconds };
        Self { id, work, document, media_type, details }
    }
}

/// Those of a work: of the whole work first, then by title.
pub async fn list(db: impl Into<At<'_>>, work: Uuid) -> Result<Vec<Recording>> {
    let rows = ask!(
        rows Row,
        db,
        "SELECT id, work, document, media_type, title, kind, origin, part, instrument, number, duration_seconds
         FROM notenwart.recordings WHERE work = $1 ORDER BY kind = 'practice', lower(title), created_at",
        work
    )?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn find(db: impl Into<At<'_>>, organisation: Uuid, id: Uuid) -> Result<Option<Recording>> {
    let row = ask!(
        row Row,
        db,
        "SELECT r.id, r.work, r.document, r.media_type, r.title, r.kind, r.origin, r.part, r.instrument, r.number,
                r.duration_seconds
         FROM notenwart.recordings r JOIN notenwart.works w ON w.id = r.work
         WHERE w.organisation = $1 AND r.id = $2",
        organisation,
        id
    )?;
    Ok(row.map(Into::into))
}

/// Under which title a work has a file already.
pub async fn known_as(db: impl Into<At<'_>>, work: Uuid, sha256: &[u8]) -> Result<Option<String>> {
    ask!(value _, db, "SELECT title FROM notenwart.recordings WHERE work = $1 AND sha256 = $2", work, sha256)
}

pub async fn insert(db: impl Into<At<'_>>, new: New<'_>, details: &Details) -> Result<Uuid> {
    ask!(
        only _,
        db,
        "INSERT INTO notenwart.recordings (work, document, media_type, sha256, created_by, title, kind, origin, part,
             instrument, number, duration_seconds)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) RETURNING id",
        new.work,
        new.document,
        new.media_type,
        new.sha256,
        new.by,
        details.title,
        details.kind.id(),
        details.origin.id(),
        details.part,
        details.instrument,
        details.number,
        details.duration_seconds
    )
}

/// Writes the details anew; how long it is stays if it is not said. Whether there is such a recording.
pub async fn update(db: impl Into<At<'_>>, id: Uuid, details: &Details) -> Result<bool> {
    let done = ask!(
        done,
        db,
        "UPDATE notenwart.recordings SET title = $2, kind = $3, origin = $4, part = $5, instrument = $6, number = $7,
             duration_seconds = coalesce($8, duration_seconds)
         WHERE id = $1",
        id,
        details.title,
        details.kind.id(),
        details.origin.id(),
        details.part,
        details.instrument,
        details.number,
        details.duration_seconds
    )?;
    Ok(done > 0)
}

pub async fn remove(db: impl Into<At<'_>>, id: Uuid) -> Result<()> {
    ask!(done, db, "DELETE FROM notenwart.recordings WHERE id = $1", id)?;
    Ok(())
}
