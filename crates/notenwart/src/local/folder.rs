// SPDX-License-Identifier: AGPL-3.0-or-later
//! The data folder of notenwart on one device: one secret, kept outside of it, opens everything in it.
//!
//! - `notenwart.json`: the format, which secret it takes, and how to tell whether one is the right one; nothing about
//!   anyone.
//! - `notenwart.db`: notenwart's own tables, encrypted.
//! - `copies`: of the tables, each from before a newer notenwart changed them, encrypted as they are.
//! - `aktujo`: the library's space – documents and their originals –, as aktujo keeps it, encrypted.
//! - `lock`: held by the one program that works in it.

use std::{
    fmt,
    fs::{self, File, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
};

use aktujo_service::{FileKeys, KeyError, KeyStore};
use kernoid_codec::base64::hex;
use kernoid_crypt::{
    keystore,
    secret::{eq, keyed, random},
};
use serde::{Deserialize, Serialize};

use super::{Code, Failed};

const FORMAT: u32 = 1;
const ABOUT: &str = "notenwart.json";
const TABLES: &str = "notenwart.db";
/// What secrets are kept under in the key store of the system, each by the name in [`About`].
const SERVICE: &str = "notenwart";

/// Where the secret of the folder is.
#[derive(Debug, Clone)]
pub enum Key {
    /// With whoever started the program, who keeps it.
    Given([u8; 32]),
    /// In the key store of the system.
    System,
    /// In a file of its own.
    File(PathBuf),
}

#[derive(Debug, Serialize, Deserialize)]
struct About {
    format: u32,
    /// The name of its secret.
    key: String,
    /// Made from the secret, which cannot be made from it.
    check: String,
}

/// A folder this program alone works in, and its secret.
pub(super) struct Folder {
    path: PathBuf,
    secret: [u8; 32],
    _lock: File,
}

impl fmt::Debug for Folder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Folder").field("path", &self.path).finish_non_exhaustive()
    }
}

impl Folder {
    /// The folder at `path`, made if it is not there. `waiting` is called before the key store of the system is asked,
    /// which may ask the person. Takes its time.
    pub(super) fn open(path: &Path, key: &Key, waiting: impl Fn()) -> Result<Self, Failed> {
        let broken = |error: io::Error| Failed::new(Code::Folder, format!("{}: {error}", path.display()));
        make(path).map_err(broken)?;
        let lock = File::options().create(true).truncate(false).write(true).open(path.join("lock")).map_err(broken)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                let said = format!("notenwart runs with {} already", path.display());
                return Err(Failed::new(Code::InUse, said));
            }
            Err(TryLockError::Error(error)) => return Err(broken(error)),
        }
        let secret = match fs::read(path.join(ABOUT)) {
            Ok(about) => known(path, &about, key, waiting)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if path.join(TABLES).exists() {
                    let said = format!("{} is missing in {}", ABOUT, path.display());
                    return Err(Failed::new(Code::Folder, said));
                }
                begin(path, key, waiting)?
            }
            Err(error) => return Err(broken(error)),
        };
        Ok(Self { path: path.to_owned(), secret, _lock: lock })
    }

    pub(super) fn tables(&self) -> PathBuf {
        self.path.join(TABLES)
    }

    pub(super) fn documents(&self) -> PathBuf {
        self.path.join("aktujo")
    }

    /// The key of notenwart's own tables.
    pub(super) fn tables_key(&self) -> [u8; 32] {
        keyed(&self.secret, b"notenwart/tables")
    }

    /// What aktujo asks for the secret of its folder: one made from this folder's.
    pub(super) fn documents_keys(&self) -> impl KeyStore + use<> {
        Derived(keyed(&self.secret, b"notenwart/aktujo folder"))
    }
}

struct Derived([u8; 32]);

impl KeyStore for Derived {
    fn get(&self, _: &str) -> Result<Option<[u8; 32]>, KeyError> {
        Ok(Some(self.0))
    }

    fn set(&self, _: &str, _: &[u8; 32]) -> Result<(), KeyError> {
        Err(KeyError("it is made from another".into()))
    }
}

/// Readable for the person alone, as far as the system knows such a thing.
fn make(path: &Path) -> io::Result<()> {
    if let Some(above) = path.parent() {
        fs::create_dir_all(above)?;
    }
    #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix has rights to set"))]
    let mut folder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
    match folder.create(path) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => Ok(()),
        made => made,
    }
}

fn check(secret: &[u8; 32]) -> String {
    hex::encode(keyed(secret, b"notenwart/check"))
}

fn known(path: &Path, about: &[u8], key: &Key, waiting: impl Fn()) -> Result<[u8; 32], Failed> {
    let unread = |error: serde_json::Error| Failed::new(Code::Folder, format!("{ABOUT} cannot be read: {error}"));
    // The format first: a newer one may look different.
    let about: serde_json::Value = serde_json::from_slice(about).map_err(unread)?;
    if about["format"].as_u64().is_some_and(|format| format > FORMAT.into()) {
        return Err(Failed::newer(path));
    }
    let about: About = serde_json::from_value(about).map_err(unread)?;
    let secret = match key {
        Key::Given(secret) => Some(*secret),
        Key::System => {
            waiting();
            from_system(&about.key)?
        }
        Key::File(file) => FileKeys::new(file).get("").map_err(|error| Failed::new(Code::Key, error.0))?,
    };
    let place = path.display();
    let secret = secret.ok_or_else(|| {
        Failed::new(
            Code::Key,
            format!("the key of {place} is not there any more; without it, nobody can read the folder"),
        )
    })?;
    if !eq(check(&secret).as_bytes(), about.check.as_bytes()) {
        return Err(Failed::new(Code::Key, format!("this is not the key of {place}")));
    }
    Ok(secret)
}

/// A new folder. The secret is kept before anything is encrypted with it.
fn begin(path: &Path, key: &Key, waiting: impl Fn()) -> Result<[u8; 32], Failed> {
    let other = |error: &dyn std::fmt::Display| Failed::new(Code::Other, error.to_string());
    let name = hex::encode(random::<16>().map_err(|error| other(&error))?);
    let secret = match key {
        Key::Given(secret) => *secret,
        Key::System => {
            waiting();
            let secret = random::<32>().map_err(|error| other(&error))?;
            keystore::set(SERVICE, &name, &secret).map_err(refused)?;
            if from_system(&name)? != Some(secret) {
                return Err(Failed::new(Code::KeyStore, "the key store of the system did not keep the key".into()));
            }
            secret
        }
        Key::File(file) => {
            let keys = FileKeys::new(file);
            let failed = |error: KeyError| Failed::new(Code::Key, error.0);
            match keys.get("").map_err(failed)? {
                Some(secret) => secret,
                None => {
                    let secret = random::<32>().map_err(|error| other(&error))?;
                    keys.set("", &secret).map_err(failed)?;
                    secret
                }
            }
        }
    };
    let about = About { format: FORMAT, key: name, check: check(&secret) };
    write(path, &about).map_err(|error| Failed::new(Code::Folder, format!("{}: {error}", path.display())))?;
    Ok(secret)
}

/// Whole or not at all.
fn write(path: &Path, about: &About) -> io::Result<()> {
    let draft = path.join(format!("{ABOUT}.new"));
    let mut file = File::create(&draft)?;
    file.write_all(&serde_json::to_vec_pretty(about)?)?;
    file.sync_all()?;
    drop(file);
    fs::rename(draft, path.join(ABOUT))
}

fn from_system(name: &str) -> Result<Option<[u8; 32]>, Failed> {
    let Some(secret) = keystore::get(SERVICE, name).map_err(refused)? else { return Ok(None) };
    let secret = secret.try_into();
    secret.map(Some).map_err(|_| Failed::new(Code::Key, "the entry in the key store is not a key".into()))
}

fn refused(error: keystore::Error) -> Failed {
    Failed::new(Code::KeyStore, format!("{error} – a file can keep the key instead: --key-file"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(path: &Path, key: &Key) -> Result<Folder, Code> {
        Folder::open(path, key, || panic!("the key store of the system is not asked")).map_err(|failed| failed.code)
    }

    #[test]
    fn a_folder_opens_with_its_own_key_alone_and_once_at_a_time() {
        let above = std::env::temp_dir().join(format!("notenwart-folder-{}", uuid::Uuid::new_v4().simple()));
        let path = above.join("library");
        let folder = open(&path, &Key::Given([7; 32])).unwrap();
        assert_ne!(folder.tables_key(), folder.documents_keys().get("").unwrap().unwrap());
        assert_eq!(open(&path, &Key::Given([7; 32])).err(), Some(Code::InUse));
        drop(folder);
        assert_eq!(open(&path, &Key::Given([8; 32])).err(), Some(Code::Key));
        let file = above.join("key");
        assert_eq!(open(&path, &Key::File(file.clone())).err(), Some(Code::Key));
        assert!(!file.exists(), "no new key for a folder that has one");
        assert!(open(&path, &Key::Given([7; 32])).is_ok());

        let about = fs::read_to_string(path.join(ABOUT)).unwrap();
        assert!(!about.contains(&hex::encode([7; 32])));
        fs::write(path.join(ABOUT), about.replace("\"format\": 1", "\"format\": 2")).unwrap();
        assert_eq!(open(&path, &Key::Given([7; 32])).err(), Some(Code::NewerData));

        let other = above.join("other");
        drop(open(&other, &Key::File(file.clone())).unwrap());
        assert!(open(&other, &Key::File(file)).is_ok());
        fs::remove_dir_all(above).unwrap();
    }
}
