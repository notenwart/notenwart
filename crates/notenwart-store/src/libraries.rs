// SPDX-License-Identifier: AGPL-3.0-or-later
//! Which space of an organisation is its library.

use sqlx::Result;
use uuid::Uuid;

use crate::db::{At, Tx, ask};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Library {
    pub space: String,
    /// The group of the space with everyone who looks after the library.
    pub staff: String,
    pub language: String,
    /// Whether pictures of people are shown.
    pub pictures: bool,
    /// The version of its logo.
    pub logo: Option<String>,
}

pub async fn find(db: impl Into<At<'_>>, organisation: Uuid) -> Result<Option<Library>> {
    ask!(
        row Library,
        db,
        r#"SELECT space, staff, language, pictures, g.version AS "logo?"
           FROM notenwart.libraries l LEFT JOIN notenwart.logos g ON g.organisation = l.organisation AND g.ensemble IS NULL
           WHERE l.organisation = $1"#,
        organisation
    )
}

/// The organisations with a library.
pub async fn organisations(db: impl Into<At<'_>>) -> Result<Vec<Uuid>> {
    ask!(values _, db, "SELECT organisation FROM notenwart.libraries ORDER BY created_at")
}

pub async fn insert(db: &mut Tx, organisation: Uuid, space: &str, staff: &str, language: &str) -> Result<()> {
    ask!(
        done,
        db,
        "INSERT INTO notenwart.libraries (organisation, space, staff, language) VALUES ($1, $2, $3, $4)",
        organisation,
        space,
        staff,
        language
    )?;
    Ok(())
}

pub async fn show_pictures(db: impl Into<At<'_>>, organisation: Uuid, pictures: bool) -> Result<()> {
    ask!(done, db, "UPDATE notenwart.libraries SET pictures = $2 WHERE organisation = $1", organisation, pictures)?;
    Ok(())
}

/// Removes the library of an organisation with everything in it.
pub async fn remove(db: impl Into<At<'_>>, organisation: Uuid) -> Result<()> {
    ask!(done, db, "DELETE FROM notenwart.libraries WHERE organisation = $1", organisation)?;
    Ok(())
}

/// How much a library holds, and which steps of setting it up its admins ticked.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Holds {
    pub ensembles: i64,
    pub works: i64,
    pub parts: i64,
    pub recordings: i64,
    #[sqlx(json)]
    pub steps_done: Vec<String>,
}

pub async fn holds(db: impl Into<At<'_>>, organisation: Uuid) -> Result<Holds> {
    ask!(
        one Holds,
        db,
        r#"SELECT (SELECT count(*) FROM notenwart.ensembles WHERE organisation = $1) AS "ensembles!",
                  (SELECT count(*) FROM notenwart.works WHERE organisation = $1) AS "works!",
                  (SELECT count(*) FROM notenwart.parts p JOIN notenwart.works w ON w.id = p.work
                   WHERE w.organisation = $1) AS "parts!",
                  (SELECT count(*) FROM notenwart.recordings r JOIN notenwart.works w ON w.id = r.work
                   WHERE w.organisation = $1) AS "recordings!",
                  steps_done
           FROM notenwart.libraries WHERE organisation = $1"#,
        organisation
    )
}

pub async fn tick(db: impl Into<At<'_>>, organisation: Uuid, step: &str, done: bool) -> Result<()> {
    ask!(
        done,
        db,
        "UPDATE notenwart.libraries
         SET steps_done = array_remove(steps_done, $2) || CASE WHEN $3 THEN ARRAY[$2] ELSE '{}' END
         WHERE organisation = $1"
            / "UPDATE libraries SET steps_done = (
               SELECT json_group_array(value) FROM (
                   SELECT value FROM json_each(libraries.steps_done) WHERE value <> $2
                   UNION ALL SELECT $2 WHERE $3))
           WHERE organisation = $1",
        organisation,
        step,
        done
    )?;
    Ok(())
}
