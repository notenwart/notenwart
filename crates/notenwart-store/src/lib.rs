// SPDX-License-Identifier: AGPL-3.0-or-later
//! The tables of notenwart and every query on them: on a server in PostgreSQL – the schema `notenwart`, beside those of kernoid
//! and aktujo in the same database –, on one device in SQLite ([`sqlite`]). One function for each query, in the module of the
//! feature that uses it; those for PostgreSQL are checked by sqlx when they are compiled, and most are used for both ([`Db`]).
//! A function that takes PostgreSQL is for what there is on a server alone. A function takes the database or a transaction, so `notenwart-service` decides what happens together;
//! it holds the rules, this crate the SQL.

mod db;
pub mod device;
pub mod ensembles;
pub mod guests;
pub mod instruments;
pub mod libraries;
pub mod loans;
pub mod logos;
pub mod markings;
pub mod moving;
pub mod news;
pub mod privacy;
pub mod programmes;
pub mod recordings;
pub mod sharing;
pub mod sqlite;
pub mod works;

pub use db::{At, Db, Tx};
use kernoid_config::Database;
use sqlx::migrate::{MigrateError, Migrator};
pub use sqlx::{Error, PgConnection, PgPool};
use sqlx::{Postgres, Transaction};

/// Append-only: one that was released is never changed.
static MIGRATOR: Migrator = sqlx::migrate!();

/// The schema of notenwart's tables.
const SCHEMA: &str = "notenwart";

/// Why the tables could not be made or reached.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Owner(#[from] kernoid_store::OwnerError),
    #[error(transparent)]
    Migrate(#[from] MigrateError),
    #[error(transparent)]
    Database(#[from] Error),
    #[error("these tables are of a newer notenwart; they were left as they are")]
    Newer,
    #[error("SQLite did not start: {0}")]
    Sqlite(String),
    #[error("this build cannot encrypt its tables: SQLCipher is missing")]
    NotEncrypted,
    #[error(
        "the tables have to change for this notenwart, and no copy of them could be made before; they were left as they are: {0}"
    )]
    NoCopy(String),
}

/// Brings the tables up to date as the owner of the database (`migrate_url`, else `url`), lets the role the server works
/// as use them, and connects as that role. `config` is kernoid's.
pub async fn open(config: &Database) -> Result<PgPool, StoreError> {
    let config = Database { schema: Some(SCHEMA.to_owned()), ..config.clone() };
    let owner = kernoid_store::connect_owner(&config).await?;
    let role = kernoid_store::runtime_role(&config)?;
    let made = make(&owner, &role).await;
    owner.close().await;
    made?;
    Ok(kernoid_store::connect(&config).await?)
}

async fn make(owner: &PgPool, role: &str) -> Result<(), StoreError> {
    // Before the migrations, whose own table is in the schema; asked first, as making one needs a right on the database
    // even where it is there.
    let there = sqlx::query_scalar!(r#"SELECT to_regnamespace($1) IS NOT NULL AS "there!""#, SCHEMA);
    if !there.fetch_one(owner).await? {
        sqlx::query!("CREATE SCHEMA IF NOT EXISTS notenwart").execute(owner).await?;
    }
    MIGRATOR.run(owner).await?;
    let own = sqlx::query_scalar!(r#"SELECT current_user = $1 AS "own!""#, role).fetch_one(owner).await?;
    if !own {
        // The name of a role cannot be a parameter of GRANT.
        sqlx::query!("SELECT notenwart.let_use($1)", role).execute(owner).await?;
    }
    Ok(())
}

/// Starts a transaction in which a part of kernoid finds its tables, too, in the schema `kernoid`. Those here are always
/// named with their own.
pub async fn begin_with(db: &PgPool, kernoid: &str) -> Result<Transaction<'static, Postgres>, Error> {
    let mut tx = db.begin().await?;
    sqlx::query!("SELECT set_config('search_path', $1, true)", kernoid).fetch_one(&mut *tx).await?;
    Ok(tx)
}

/// Whether an error is that something of this name is there already.
pub fn is_taken(error: &Error) -> bool {
    error.as_database_error().is_some_and(|error| error.is_unique_violation())
}

/// Whether an error is that the tables do not take a value.
pub fn is_refused(error: &Error) -> bool {
    error.as_database_error().is_some_and(|error| {
        let code = error.code();
        // PostgreSQL's classes for values: what none can be (22), and what none may be (23).
        error.is_check_violation()
            || error.is_foreign_key_violation()
            || code.is_some_and(|code| code.len() == 5 && (code.starts_with("22") || code.starts_with("23")))
    })
}

/// Whether an error is that something it names is not there any more.
pub fn is_gone(error: &Error) -> bool {
    error.as_database_error().is_some_and(|error| error.is_foreign_key_violation())
}
