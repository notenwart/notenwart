// SPDX-License-Identifier: AGPL-3.0-or-later
//! The logos of libraries – where no ensemble is named – and of ensembles.

use sqlx::Result;
use uuid::Uuid;

use crate::db::{At, ask};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Logo {
    pub media_type: String,
    pub bytes: Vec<u8>,
    pub version: String,
}

pub async fn find(db: impl Into<At<'_>>, organisation: Uuid, ensemble: Option<Uuid>) -> Result<Option<Logo>> {
    ask!(
        row Logo,
        db,
        r#"SELECT media_type, bytes, version AS "version!" FROM notenwart.logos
           WHERE organisation = $1 AND ensemble IS NOT DISTINCT FROM $2"#,
        organisation,
        ensemble
    )
}

/// In place of the one that is there, if any.
pub async fn put(
    db: impl Into<At<'_>>,
    organisation: Uuid,
    ensemble: Option<Uuid>,
    media_type: &str,
    bytes: &[u8],
) -> Result<()> {
    ask!(
        done,
        db,
        "INSERT INTO notenwart.logos (organisation, ensemble, media_type, bytes) VALUES ($1, $2, $3, $4)
         ON CONFLICT (organisation, ensemble) DO UPDATE SET media_type = excluded.media_type, bytes = excluded.bytes"
        / "INSERT INTO logos (organisation, ensemble, media_type, bytes, version) VALUES ($1, $2, $3, $4, hex(randomblob(8)))
           ON CONFLICT (organisation, coalesce(ensemble, x'')) DO UPDATE
           SET media_type = excluded.media_type, bytes = excluded.bytes, version = excluded.version",
        organisation,
        ensemble,
        media_type,
        bytes
    )?;
    Ok(())
}

pub async fn remove(db: impl Into<At<'_>>, organisation: Uuid, ensemble: Option<Uuid>) -> Result<()> {
    ask!(
        done,
        db,
        "DELETE FROM notenwart.logos WHERE organisation = $1 AND ensemble IS NOT DISTINCT FROM $2",
        organisation,
        ensemble
    )?;
    Ok(())
}
