// SPDX-License-Identifier: AGPL-3.0-or-later
//! Whose device it is, in the tables of one device.

use sqlx::Result;
use uuid::Uuid;

use crate::{Db, Error};

/// The one person, and what stands for their organisation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub organisation: Uuid,
    pub person: Uuid,
    pub name: String,
}

/// Whose device it is, known from the first call on. `name` is a new one for them, `else_name` the one they get if they
/// have none.
pub async fn owner(db: &Db, name: Option<&str>, else_name: &str) -> Result<Owner> {
    // Only a device has these tables.
    let Db::Sqlite(pool) = db else { return Err(Error::RowNotFound) };
    let (organisation, person, name) = sqlx::query_as(
        "INSERT INTO device (only, organisation, person, name) VALUES (1, $1, $2, coalesce($3, $4))
         ON CONFLICT (only) DO UPDATE SET name = coalesce($3, name)
         RETURNING organisation, person, name",
    )
    .bind(Uuid::new_v4())
    .bind(Uuid::new_v4())
    .bind(name)
    .bind(else_name)
    .fetch_one(pool)
    .await?;
    Ok(Owner { organisation, person, name })
}
