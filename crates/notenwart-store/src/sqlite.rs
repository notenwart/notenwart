// SPDX-License-Identifier: AGPL-3.0-or-later
//! The tables on one device, in an SQLite file encrypted with SQLCipher.

use std::{
    cmp::Ordering,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use kernoid_spaces::store::start_sqlite;
use sqlx::{
    ConnectOptions, SqlitePool,
    migrate::{MigrateError, Migrator},
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

use crate::StoreError;

/// Append-only, as the one for PostgreSQL.
static MIGRATOR: Migrator = sqlx::migrate!("./migrations-sqlite");

/// The folder beside the file for copies of it, each from before its tables changed.
const COPIES: &str = "copies";
/// How many of them are kept.
const KEPT: usize = 3;

/// Opens the tables in the file at `path`, which `key` encrypts, and brings them up to date. A file that is not there is
/// made. One of a newer notenwart is refused and left as it is; before one of an older is changed, `migrating` is called
/// and a copy of it goes into the folder `copies` beside it, encrypted with the same key. Without the copy nothing is changed.
///
/// Close it before the program ends: every connection has a thread of its own, and one that still works while SQLCipher is
/// taken down with the program crashes it.
pub async fn open(path: &Path, key: &[u8; 32], migrating: impl FnOnce()) -> Result<SqlitePool, StoreError> {
    open_with(&MIGRATOR, path, key, migrating).await
}

async fn open_with(
    migrator: &Migrator,
    path: &Path,
    key: &[u8; 32],
    migrating: impl FnOnce(),
) -> Result<SqlitePool, StoreError> {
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
    if let Err(error) = bring_up_to_date(migrator, &pool, path, migrating).await {
        pool.close().await;
        return Err(error);
    }
    Ok(pool)
}

async fn bring_up_to_date(
    migrator: &Migrator,
    db: &SqlitePool,
    path: &Path,
    migrating: impl FnOnce(),
) -> Result<(), StoreError> {
    // SQLite without SQLCipher takes a key silently and writes everything for all to read.
    let cipher: Option<String> = sqlx::query_scalar("PRAGMA cipher_version").fetch_optional(db).await?;
    if cipher.is_none_or(|version| version.is_empty()) {
        return Err(StoreError::NotEncrypted);
    }
    let copies = path.with_file_name(COPIES);
    let behind = behind(migrator, db).await?;
    if let Some(version) = behind {
        migrating();
        copy(db, &copies, version).await.map_err(StoreError::NoCopy)?;
    }
    migrator.run(db).await.map_err(|error| match error {
        MigrateError::VersionMissing(_) => StoreError::Newer,
        error => error.into(),
    })?;
    if behind.is_some() {
        // The tables are changed; what cannot be removed now is after the next change.
        let _ = thin_out(&copies);
    }
    Ok(())
}

/// The version of the tables if there are any and they lack migrations.
async fn behind(migrator: &Migrator, db: &SqlitePool) -> Result<Option<i64>, StoreError> {
    let is_new = "SELECT NOT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = '_sqlx_migrations')";
    if sqlx::query_scalar(is_new).fetch_one(db).await? {
        return Ok(None);
    }
    let last: Option<i64> = sqlx::query_scalar("SELECT max(version) FROM _sqlx_migrations").fetch_one(db).await?;
    Ok(last.filter(|last| migrator.iter().any(|migration| migration.version > *last)))
}

/// Copies the tables into the folder, as those of their version: a start that broke off leaves no second copy. Sees to it
/// that the change has room, too.
async fn copy(db: &SqlitePool, copies: &Path, version: i64) -> Result<(), String> {
    let failed = |error: io::Error| format!("{}: {error}", copies.display());
    make(copies).map_err(failed)?;
    let (new, name) = (copies.join("new.db"), copies.join(format!("{version:04}.db")));
    // Left by a start that broke off.
    gone(&new).map_err(failed)?;
    // SQLite writes into an empty file, encrypted with the key of the connection, and leaves its rights as they are.
    let mut file = File::options();
    file.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut file, 0o600);
    let file = file.open(&new).map_err(failed)?;
    let written = sqlx::query("VACUUM INTO $1").bind(new.to_str()).execute(db).await;
    if let Err(error) = written.map_err(io::Error::other).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = gone(&new);
        return Err(failed(error));
    }
    drop(file);
    let room = copies.join("room");
    // Writing says it for every system and quota; asking how much is free does not.
    let has_room = take_room(&new, &room);
    gone(&room).map_err(failed)?;
    if let Err(error) = has_room.and_then(|()| fs::rename(&new, &name)) {
        let _ = gone(&new);
        return Err(failed(error));
    }
    Ok(())
}

/// Writes the copy once more, byte for byte, which fails where there is no room for it: as it is encrypted, no file system
/// makes it smaller, and one told to copy a file may share its blocks instead.
fn take_room(copy: &Path, room: &Path) -> io::Result<()> {
    let (mut from, mut to) = (File::open(copy)?, File::create(room)?);
    let mut piece = vec![0; 1 << 20];
    loop {
        match from.read(&mut piece)? {
            0 => return to.sync_all(),
            length => to.write_all(&piece[..length])?,
        }
    }
}

/// Leaves the copies of the newest versions.
fn thin_out(copies: &Path) -> io::Result<()> {
    let mut versions: Vec<(i64, PathBuf)> = fs::read_dir(copies)?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let version = path.file_name()?.to_str()?.strip_suffix(".db")?.parse().ok()?;
            Some((version, path))
        })
        .collect();
    versions.sort();
    let old = versions.len().saturating_sub(KEPT);
    versions.iter().take(old).try_for_each(|(_, path)| gone(path))
}

/// Readable for the person alone, as far as the system knows such a thing.
fn make(folder: &Path) -> io::Result<()> {
    #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix has rights to set"))]
    let mut new = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
    match new.create(folder) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && folder.is_dir() => Ok(()),
        made => made,
    }
}

fn gone(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        gone => gone,
    }
}

/// Compares without telling upper from lower case, as `lower()` does in PostgreSQL.
fn folded(one: &str, other: &str) -> Ordering {
    let lower = |text: &str| text.chars().flat_map(char::to_lowercase).collect::<Vec<_>>();
    lower(one).cmp(&lower(other))
}

#[cfg(test)]
mod tests {
    use sqlx::{
        AssertSqlSafe, SqlSafeStr,
        migrate::{Migration, MigrationType},
    };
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

    /// Migrations up to a version, each of the later ones an empty table.
    fn up_to(last: i64) -> Migrator {
        let mut all: Vec<Migration> = MIGRATOR.iter().cloned().collect();
        let first = all.last().unwrap().version;
        for version in first + 1..=last {
            let sql = AssertSqlSafe(format!("CREATE TABLE later_{version} (id integer) STRICT")).into_sql_str();
            all.push(Migration::new(version, "later".into(), MigrationType::Simple, sql, false));
        }
        Migrator::with_migrations(all)
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> =
            fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn before_the_tables_change_they_are_copied() {
        let folder = Folder::new();
        let (path, copies) = (folder.0.join("notenwart.db"), folder.0.join(COPIES));
        let now = MIGRATOR.iter().last().unwrap().version;
        let db = open(&path, &[7; 32], || panic!("nothing to change")).await.unwrap();
        library(&db).await;
        db.close().await;
        open(&path, &[7; 32], || panic!("nothing to change")).await.unwrap().close().await;
        assert!(!copies.exists());

        // What a start that broke off left is no obstacle.
        fs::create_dir(&copies).unwrap();
        for left in ["new.db", "room"] {
            fs::write(copies.join(left), "left").unwrap();
        }
        for version in now + 1..=now + 5 {
            let mut told = false;
            open_with(&up_to(version), &path, &[7; 32], || told = true).await.unwrap().close().await;
            assert!(told);
        }
        // The newest three, each as it was before the change.
        let kept: Vec<String> = (now + 2..=now + 4).map(|version| format!("{version:04}.db")).collect();
        assert_eq!(names(&copies), kept);
        let copy = copies.join(&kept[0]);
        let bytes = fs::read(&copy).unwrap();
        for plain in [b"SQLite format 3".as_slice(), b"CREATE TABLE", b"staff"] {
            assert!(!bytes.windows(plain.len()).any(|window| window == plain));
        }
        assert!(open_with(&up_to(now + 2), &copy, &[8; 32], || {}).await.is_err());
        // The notenwart it was made by goes on with it.
        let db = open_with(&up_to(now + 2), &copy, &[7; 32], || panic!("nothing to change")).await.unwrap();
        let space: String = sqlx::query_scalar("SELECT space FROM libraries").fetch_one(&db).await.unwrap();
        assert_eq!(space, "space");
        db.close().await;
    }

    #[tokio::test]
    async fn without_a_copy_the_tables_stay_as_they_are() {
        let folder = Folder::new();
        let path = folder.0.join("notenwart.db");
        let now = MIGRATOR.iter().last().unwrap().version;
        open(&path, &[7; 32], || {}).await.unwrap().close().await;
        fs::write(folder.0.join(COPIES), "in the way").unwrap();
        let refused = open_with(&up_to(now + 1), &path, &[7; 32], || {}).await;
        assert!(matches!(refused, Err(StoreError::NoCopy(_))));
        open(&path, &[7; 32], || panic!("nothing to change")).await.unwrap().close().await;
    }
}
