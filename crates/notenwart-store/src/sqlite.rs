// SPDX-License-Identifier: AGPL-3.0-or-later
//! The tables on one device, in an SQLite file encrypted with SQLCipher.

use std::{cmp::Ordering, path::Path};

use kernoid_spaces::store::start_sqlite;
use sqlx::{
    ConnectOptions, SqlitePool,
    migrate::{MigrateError, Migrator},
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

use crate::StoreError;

/// Append-only, as the one for PostgreSQL.
static MIGRATOR: Migrator = sqlx::migrate!("./migrations-sqlite");

/// Opens the tables in the file at `path`, which `key` encrypts, and brings them up to date. A file that is not there is
/// made. One of a newer notenwart is refused and left as it is; before one of an older is changed, `migrating` is called.
///
/// Close it before the program ends: every connection has a thread of its own, and one that still works while SQLCipher is
/// taken down with the program crashes it.
pub async fn open(path: &Path, key: &[u8; 32], migrating: impl FnOnce()) -> Result<SqlitePool, StoreError> {
    // SQLCipher is not ready for two first connections at once.
    start_sqlite().map_err(|error| StoreError::Sqlite(error.to_string()))?;
    let hex: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        // The key as it is, not a passphrase to derive one from.
        .pragma("key", format!("\"x'{hex}'\""))
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Full)
        .foreign_keys(true)
        .collation("folded", folded)
        // The key is a statement: it must not get into a log.
        .disable_statement_logging();
    let pool = SqlitePoolOptions::new().max_connections(4).connect_with(options).await?;
    // SQLite without SQLCipher takes a key silently and writes everything for all to read.
    let cipher: Option<String> = sqlx::query_scalar("PRAGMA cipher_version").fetch_optional(&pool).await?;
    let ready = if cipher.is_none_or(|version| version.is_empty()) {
        Err(StoreError::NotEncrypted)
    } else {
        if is_behind(&pool).await {
            migrating();
        }
        MIGRATOR.run(&pool).await.map_err(|error| match error {
            MigrateError::VersionMissing(_) => StoreError::Newer,
            error => error.into(),
        })
    };
    if let Err(error) = ready {
        pool.close().await;
        return Err(error);
    }
    Ok(pool)
}

/// Whether there are tables, and migrations they lack.
async fn is_behind(db: &SqlitePool) -> bool {
    // Without the table of the migrations the file is new.
    let last = sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations").fetch_one(db).await;
    let last: Option<i64> = last.unwrap_or_default();
    last.is_some_and(|last| MIGRATOR.iter().any(|migration| migration.version > last))
}

/// Compares without telling upper from lower case, as `lower()` does in PostgreSQL.
fn folded(one: &str, other: &str) -> Ordering {
    let lower = |text: &str| text.chars().flat_map(char::to_lowercase).collect::<Vec<_>>();
    lower(one).cmp(&lower(other))
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new() -> Self {
            let folder = std::env::temp_dir().join(format!("notenwart-store-{}", Uuid::new_v4().simple()));
            std::fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    async fn library(db: &SqlitePool) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query("INSERT INTO libraries (organisation, space, staff, language) VALUES ($1, 'space', 'staff', 'de')")
            .bind(id)
            .execute(db)
            .await
            .unwrap();
        id
    }

    #[tokio::test]
    async fn without_the_key_the_file_is_noise() {
        let folder = Folder::new();
        let path = folder.0.join("notenwart.db");
        let db = open(&path, &[7; 32], || {}).await.unwrap();
        let id = library(&db).await;
        sqlx::query("INSERT INTO works (organisation, title) VALUES ($1, 'Kaiserwalzer')")
            .bind(id)
            .execute(&db)
            .await
            .unwrap();
        // With the log beside it, and after it was written into the file.
        for closed in [false, true] {
            if closed {
                db.close().await;
            }
            for entry in std::fs::read_dir(&folder.0).unwrap() {
                let bytes = std::fs::read(entry.unwrap().path()).unwrap();
                for plain in [b"Kaiserwalzer".as_slice(), b"SQLite format 3", b"CREATE TABLE"] {
                    assert!(!bytes.windows(plain.len()).any(|window| window == plain));
                }
            }
        }
        assert!(open(&path, &[8; 32], || {}).await.is_err());
        let db = open(&path, &[7; 32], || {}).await.unwrap();
        let title: String = sqlx::query_scalar("SELECT title FROM works").fetch_one(&db).await.unwrap();
        assert_eq!(title, "Kaiserwalzer");
        db.close().await;
    }

    #[tokio::test]
    async fn ids_are_uuids_and_names_are_taken_in_any_case() {
        let folder = Folder::new();
        let db = open(&folder.0.join("notenwart.db"), &[7; 32], || {}).await.unwrap();
        let id = library(&db).await;
        let add = async |name: &str| -> Result<Uuid, sqlx::Error> {
            sqlx::query_scalar("INSERT INTO ensembles (organisation, name) VALUES ($1, $2) RETURNING id")
                .bind(id)
                .bind(name)
                .fetch_one(&db)
                .await
        };
        for number in 0..50 {
            let made = add(&format!("Band {number}")).await.unwrap();
            assert_eq!((made.get_version_num(), made.get_variant()), (4, uuid::Variant::RFC4122));
        }
        add("Übungschor").await.unwrap();
        assert!(crate::is_taken(&add("ÜBUNGSCHOR").await.unwrap_err()));
        db.close().await;
    }

    #[tokio::test]
    async fn tables_of_a_newer_notenwart_are_left_alone() {
        let folder = Folder::new();
        let path = folder.0.join("notenwart.db");
        let db = open(&path, &[7; 32], || {}).await.unwrap();
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
             VALUES (9999, 'later', TRUE, x'00', 0)",
        )
        .execute(&db)
        .await
        .unwrap();
        db.close().await;
        assert!(matches!(open(&path, &[7; 32], || {}).await, Err(StoreError::Newer)));
    }
}
