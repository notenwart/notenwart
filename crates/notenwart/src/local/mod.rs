// SPDX-License-Identifier: AGPL-3.0-or-later
//! notenwart on one device, for one person: no PostgreSQL, no container, no settings, no account. The tables are in an
//! encrypted SQLite file, the documents in a space of aktujo's beside it, and only this device gets an answer.

mod folder;
mod told;

use std::{
    fmt, io,
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use aktujo_server::Account;
use aktujo_service::{AppError, Reader, Worker, Workspace};
use axum::{Router, response::Redirect, routing::get};
use kernoid_runtime::serve::listener;
use notenwart_api::local::Access;
use notenwart_core::Language;
use notenwart_service::{Caller, Choices, Device, Error, Place, Refusal, Service};
use notenwart_store::{Db, StoreError, device};
use tokio::{net::TcpListener, task::JoinHandle};
use tokio_util::sync::CancellationToken;

use folder::Folder;

pub use folder::Key;
pub use told::{Options, run};

/// Where it answers unless told otherwise: a fixed port, so that what a browser keeps for the address is found again.
pub const PORT: u16 = 8049;
/// The largest PDF, as on a server without settings.
const LARGEST: usize = 200 * 1024 * 1024;
/// How long open connections may go on once the program is told to stop.
const GRACE: Duration = Duration::from_secs(10);
/// How often the bin is looked after.
const TIDYING: Duration = Duration::from_hours(6);

/// Why it did not start, in a word for the app and a sentence for the person.
#[derive(Debug)]
pub struct Failed {
    pub code: Code,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    /// The key store of the system cannot be reached, or it refused.
    KeyStore,
    /// The key is not that of the folder, or is gone.
    Key,
    /// Something else answers at the port.
    Port,
    /// The folder cannot be used.
    Folder,
    /// notenwart runs with the folder already.
    InUse,
    /// A newer notenwart worked in the folder.
    NewerData,
    Other,
}

impl Failed {
    fn new(code: Code, message: String) -> Self {
        Self { code, message }
    }

    fn other(error: impl fmt::Display) -> Self {
        Self::new(Code::Other, error.to_string())
    }

    fn newer(folder: &Path) -> Self {
        let said = format!("a newer notenwart worked in {}; it was left as it is", folder.display());
        Self::new(Code::NewerData, said)
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Failed {}

/// What happens before it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The key store of the system is asked, which may ask the person.
    KeyStore,
    /// Tables of an older notenwart are brought up to date.
    Migrating,
}

/// What a library on this device is started with.
#[derive(Debug)]
pub struct Start {
    pub folder: PathBuf,
    pub key: Key,
    /// A new name for the person.
    pub name: Option<String>,
    /// Sets the library up with this name, if it is not yet; without it, the web app asks.
    pub library: Option<(String, Language)>,
    /// What the app gets its sessions for.
    pub secret: Option<String>,
}

/// A library on this device. [`end`](Self::end) has to be called before the program ends.
#[derive(Debug)]
pub struct Local {
    pub access: Access,
    pub app: Router,
    db: Db,
    workspace: Arc<Mutex<Workspace>>,
    device: Arc<Device>,
    told: CancellationToken,
    tidying: JoinHandle<()>,
    _folder: Arc<Folder>,
}

impl Local {
    /// Opens the library in its folder, or begins one. `step` hears what it does that can take long. The program called
    /// `aktujo_service::work_apart` first in its `main`, or `reader` reads in its own process.
    pub async fn open(
        start: Start,
        reader: Reader,
        step: impl Fn(Step) + Clone + Send + 'static,
    ) -> Result<Self, Failed> {
        let (path, key, asked) = (start.folder.clone(), start.key, step.clone());
        let folder = apart(move || Folder::open(&path, &key, || asked(Step::KeyStore))).await?;
        let folder = Arc::new(folder);
        let migrating = || step(Step::Migrating);
        let tables = notenwart_store::sqlite::open(&folder.tables(), &folder.tables_key(), migrating).await;
        let db = Db::from(tables.map_err(|error| match error {
            StoreError::Newer => Failed::newer(&start.folder),
            StoreError::NoCopy(_) => Failed::new(Code::Folder, error.to_string()),
            error => Failed::other(error),
        })?);
        match Self::with(&db, &folder, start.name, start.library, start.secret, reader).await {
            Ok(local) => Ok(local),
            Err(failed) => {
                db.close().await;
                Err(failed)
            }
        }
    }

    async fn with(
        db: &Db,
        folder: &Arc<Folder>,
        name: Option<String>,
        library: Option<(String, Language)>,
        secret: Option<String>,
        reader: Reader,
    ) -> Result<Self, Failed> {
        let name = name.map(|name| name.trim().chars().take(120).collect::<String>()).filter(|name| !name.is_empty());
        let owner = device::owner(db, name.as_deref(), &person()).await.map_err(Failed::other)?;
        let (kept, reader) = (folder.clone(), Arc::new(reader));
        let workspace = apart(move || {
            Workspace::open(&kept.documents(), &kept.documents_keys()).map_err(|error| match error {
                AppError::Folder(said) if said.contains("a newer aktujo") => Failed::new(Code::NewerData, said),
                error => Failed::other(error),
            })
        });
        let workspace = Arc::new(Mutex::new(workspace.await?));
        let worker = Worker::start(workspace.clone(), reader.clone());
        let device = Arc::new(Device::new(owner.organisation.to_string(), workspace.clone(), worker));
        let account = Account { id: owner.person.to_string(), name: owner.name, address: String::new() };
        let caller = Caller { place: Place::Device(device.clone()), account };
        let choices = Choices { largest_upload: LARGEST, ai: None, mail: false };
        let service = Service::on_device(db.clone(), reader, choices);
        if let Some((name, language)) = library {
            match service.set_up(&caller, &name, language).await {
                Ok(()) | Err(Error::Refused(Refusal::SetUpAlready)) => {}
                Err(error) => {
                    stop(&device).await;
                    return Err(Failed::other(error));
                }
            }
        }
        let told = CancellationToken::new();
        let tidying = tokio::spawn(tidy(service.clone(), caller.clone(), told.clone()));
        let own = notenwart_api::on_device(service.clone());
        let (quick, transfers) = notenwart_api::routes(service);
        let access = Access::new(caller, secret);
        let app = quick.merge(transfers).merge(own).merge(notenwart_web::routes());
        let app = app.route("/", get(async || Redirect::temporary(notenwart_web::PATH)));
        let app = aktujo_api::guarded(access.before(app));
        Ok(Self { access, app, db: db.clone(), workspace, device, told, tidying, _folder: folder.clone() })
    }

    /// What aktujo keeps: the space with the documents. Whoever holds it has to let go of it before the [end](Self::end).
    pub fn workspace(&self) -> Arc<Mutex<Workspace>> {
        self.workspace.clone()
    }

    /// Answers on `listener` until `shutdown`, then ends.
    pub async fn serve(self, listener: TcpListener, shutdown: CancellationToken) -> io::Result<()> {
        let served = listener::serve(listener, None, self.app.clone(), shutdown.cancelled_owned(), GRACE).await;
        self.end().await;
        served
    }

    /// Ends the work in the background and closes the tables.
    pub async fn end(self) {
        self.told.cancel();
        let _ = self.tidying.await;
        stop(&self.device).await;
        self.db.close().await;
    }
}

/// The place where it answers, on this device only.
pub async fn listen(port: u16) -> Result<TcpListener, Failed> {
    TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).await.map_err(|error| {
        let said = match error.kind() {
            io::ErrorKind::AddrInUse => "another program uses it".to_owned(),
            _ => error.to_string(),
        };
        Failed::new(Code::Port, format!("port {port}: {said}"))
    })
}

/// Waits for the work in the background, which may be reading a document.
async fn stop(device: &Arc<Device>) {
    let device = device.clone();
    let _ = tokio::task::spawn_blocking(move || device.stop()).await;
}

async fn tidy(service: Service, caller: Caller, told: CancellationToken) {
    loop {
        if let Err(error) = service.tidy(&caller).await {
            tracing::warn!(%error, "the bin was not looked after");
        }
        tokio::select! {
            () = told.cancelled() => return,
            () = tokio::time::sleep(TIDYING) => {}
        }
    }
}

/// On a thread that may wait.
async fn apart<T: Send + 'static>(work: impl FnOnce() -> Result<T, Failed> + Send + 'static) -> Result<T, Failed> {
    tokio::task::spawn_blocking(work).await.map_err(Failed::other)?
}

/// What the system calls the person, until they say something else.
fn person() -> String {
    let name = ["USER", "USERNAME"].into_iter().find_map(|name| std::env::var(name).ok());
    let name = name.map(|name| name.trim().chars().take(120).collect::<String>());
    name.filter(|name| !name.is_empty()).unwrap_or_else(|| "notenwart".into())
}
