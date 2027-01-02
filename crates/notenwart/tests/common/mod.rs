// SPDX-License-Identifier: AGPL-3.0-or-later
//! A server on a database of its own, for one test. `NOTENWART_TEST_POSTGRES` is the URL of a PostgreSQL in which
//! databases and roles may be made; without it these tests do nothing.
#![allow(dead_code, reason = "each test program uses its part")]

pub mod band;

use std::{
    ops::Deref,
    path::{Path, PathBuf},
    time::Duration,
};

use aktujo_server::{First, Program, Server};
use aktujo_service::{Acting, Reader, Workspace};
use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode},
    response::Response,
};
use kernoid_accounts::{Address, Identity};
use lopdf::{Document, Object, Stream, dictionary};
use notenwart::{
    Config,
    local::{Key, Local, Start},
};
use notenwart_core::Language;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use tokio::sync::{Semaphore, SemaphorePermit};
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;
use uuid::Uuid;

pub const HOST: &str = "music.example.org";
pub const PASSWORD: &str = "correct horse battery staple";
pub const API: &str = "/notenwart/api/v1";

/// How many places there are at once: PostgreSQL takes a hundred connections unless told otherwise.
static PLACES: Semaphore = Semaphore::const_new(4);

/// Where a server of a test keeps everything.
pub struct Place {
    postgres: String,
    database: String,
    folder: PathBuf,
    _room: SemaphorePermit<'static>,
}

impl Place {
    /// A new, empty place; `None` without a PostgreSQL.
    pub async fn new() -> Option<Place> {
        let Ok(postgres) = std::env::var("NOTENWART_TEST_POSTGRES") else {
            eprintln!("NOTENWART_TEST_POSTGRES is not set: not tested");
            return None;
        };
        let room = PLACES.acquire().await.unwrap();
        let id = Uuid::new_v4().simple().to_string();
        let place = Place {
            database: format!("notenwart_{id}"),
            folder: std::env::temp_dir().join(format!("notenwart-{id}")),
            postgres,
            _room: room,
        };
        std::fs::create_dir_all(&place.folder).unwrap();
        place.admin(&format!("CREATE DATABASE {}", place.database)).await;
        // The role the server works as owns nothing, as in earnest.
        place.admin(&format!("CREATE ROLE {} LOGIN PASSWORD 'test'", place.database)).await;
        Some(place)
    }

    async fn admin(&self, statement: &str) {
        let mut admin = PgConnection::connect(&self.postgres).await.unwrap();
        sqlx::query(AssertSqlSafe(statement.to_owned())).execute(&mut admin).await.unwrap();
        admin.close().await.unwrap();
    }

    /// The database, as its owner.
    pub async fn database(&self) -> PgConnection {
        let (server, _) = self.postgres.rsplit_once('/').unwrap();
        PgConnection::connect(&format!("{server}/{}", self.database)).await.unwrap()
    }

    pub fn settings(&self) -> Config {
        self.settings_with("")
    }

    /// Settings with `own` after them, sections of notenwart's own.
    pub fn settings_with(&self, own: &str) -> Config {
        self.settings_at(&format!("https://{HOST}"), "127.0.0.1:0", own)
    }

    /// Settings of a server that listens on a port of this computer, for a client of its own.
    pub fn settings_on(&self, port: u16) -> Config {
        self.settings_at(&format!("http://music.localhost:{port}"), &format!("127.0.0.1:{port}"), "")
    }

    fn settings_at(&self, public_url: &str, listen: &str, own: &str) -> Config {
        let (server, _) = self.postgres.rsplit_once('/').unwrap();
        let host = server.rsplit(['@', '/']).next().unwrap();
        let toml = format!(
            r#"
            public_url = "{public_url}"
            key_file = '{folder}/key'
            [kernoid.http]
            listen = "{listen}"
            {public}
            [kernoid.database]
            url = "postgres://{database}:test@{host}/{database}"
            migrate_url = "{server}/{database}"
            max_connections = 5
            [kernoid.blob]
            kind = "folder"
            path = '{folder}/originals'
            [kernoid.encryption]
            main_key = "{main}"
            {own}
            "#,
            public = listen
                .strip_prefix("127.0.0.1:")
                .filter(|port| *port != "0")
                .map_or(String::new(), |port| { format!("public_scheme = \"http\"\npublic_port = {port}") }),
            folder = self.folder.display(),
            database = self.database,
            main = "11".repeat(32),
        );
        Config::read(&toml, vec![]).unwrap()
    }

    /// A server with its first organisation, whose administrator is `ada@one.example`, without a library.
    pub async fn server(&self) -> Running {
        self.server_with(|| self.settings()).await
    }

    pub async fn server_with(&self, settings: impl Fn() -> Config) -> Running {
        let first =
            First { organisation: "One".into(), administrator: "ada@one.example".into(), name: Some("Ada".into()) };
        let made = notenwart::set_up(&settings().server, first).await.unwrap();
        assert!(made.created && made.link.is_some());
        let running = self.start_with(settings()).await;
        running.password("ada@one.example").await;
        running
    }

    pub async fn start(&self) -> Running {
        self.start_with(self.settings()).await
    }

    pub async fn start_with(&self, config: Config) -> Running {
        let host = config.server.public_url.split_once("://").unwrap().1.to_owned();
        // The `main` of a test is not ours: PDFs are read in its own process.
        let program = Program::new().in_process();
        let shutdown = CancellationToken::new();
        let (server, app) =
            notenwart::start_with(config, program, Reader::text_layer(), shutdown.clone()).await.unwrap();
        Running { server, client: Client { app, host }, shutdown }
    }

    /// Removes the database and the folder.
    pub async fn remove(self) {
        self.admin(&format!("DROP DATABASE {} WITH (FORCE)", self.database)).await;
        self.admin(&format!("DROP ROLE {}", self.database)).await;
        std::fs::remove_dir_all(&self.folder).unwrap();
    }
}

pub struct Running {
    pub server: Server,
    pub client: Client,
    /// Ends the server, once it is served.
    pub shutdown: CancellationToken,
}

impl Running {
    /// Counts what someone is shown.
    pub async fn counted(&self, address: &str) -> Counted {
        let account = self.account(address).await;
        let tenant = self.identity().account(account).await.unwrap().tenant.to_string();
        let organisation = self.server.organisations().get(&tenant).await.unwrap();
        Box::new(move || {
            tokio::task::block_in_place(|| {
                let persons = organisation.persons(&account.to_string()).unwrap();
                count(&Acting::new(organisation.lock(), Some(persons)))
            })
        })
    }
}

impl Deref for Running {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.client
    }
}

/// Asks notenwart, on a server or on one device.
pub struct Client {
    pub app: Router,
    /// Its name, with the port if it has one.
    pub host: String,
}

impl Running {
    pub fn identity(&self) -> &Identity {
        &self.server.kernoid().unwrap().state().identity
    }

    fn name(&self) -> &str {
        self.host.split(':').next().unwrap()
    }

    /// The id of the account of an address, contact addresses too.
    pub async fn account(&self, address: &str) -> Uuid {
        let instance = self.identity().instance_by_host(self.name()).await.unwrap().unwrap().id;
        self.identity().contact_holder(instance, address).await.unwrap().unwrap()
    }

    /// Gives an account [`PASSWORD`].
    pub async fn password(&self, address: &str) {
        self.identity().set_password(self.account(address).await, PASSWORD, "test").await.unwrap();
    }

    /// Another organisation with an account in it.
    pub async fn organisation(&self, name: &str, domain: &str, address: &str) -> Uuid {
        let identity = self.identity();
        let instance = identity.instance_by_host(self.name()).await.unwrap().unwrap().id;
        let tenant = identity.add_tenant(instance, name, "test").await.unwrap();
        let domain = kernoid_accounts::DomainName::parse(domain).unwrap();
        identity.add_tenant_domain(instance, tenant, &domain, "test").await.unwrap();
        identity.trust_tenant_domain(instance, tenant, &domain, "test").await.unwrap();
        identity.add_account(tenant, &Address::parse(address).unwrap(), "Eve", "test").await.unwrap();
        self.password(address).await;
        tenant
    }

    /// Signs in with [`PASSWORD`]; the token.
    pub async fn sign_in(&self, address: &str) -> String {
        let body = json!({ "address": address, "password": PASSWORD });
        let (status, answer) = self.send("POST", "/v1/sessions", "", body).await;
        assert_eq!(status, StatusCode::CREATED, "{answer}");
        answer["token"].as_str().unwrap().to_owned()
    }

    /// The administrator's token, with a library set up.
    pub async fn with_library(&self) -> String {
        let ada = self.sign_in("ada@one.example").await;
        let (status, answer) = self.api("POST", "/library", &ada, json!({"name": "Notes", "language": "de"})).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
        ada
    }

    /// Adds someone to the library and signs them in.
    pub async fn person(&self, admin: &str, address: &str, role: &str) -> String {
        let new = json!({"name": address, "address": address, "role": role});
        let (status, answer) = self.api("POST", "/people", admin, new).await;
        assert_eq!(status, StatusCode::CREATED, "{answer}");
        self.password(address).await;
        self.sign_in(address).await
    }
}

impl Client {
    /// Asks notenwart's API.
    pub async fn api(&self, method: &str, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        self.send(method, &format!("{API}{path}"), token, body).await
    }

    /// Sends JSON – none for `null` – with a token, or without for `""`.
    pub async fn send(&self, method: &str, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
        let answer = self.answer(method, path, token, body).await;
        let status = answer.status();
        let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    pub async fn answer(&self, method: &str, path: &str, token: &str, body: Value) -> Response {
        let mut request = Request::builder().method(method).uri(path).header("host", &self.host);
        request = request.header("content-type", "application/json");
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let body = if body.is_null() { Vec::new() } else { serde_json::to_vec(&body).unwrap() };
        self.app.clone().oneshot(request.body(Body::from(body)).unwrap()).await.unwrap()
    }

    /// Uploads a file for a work.
    pub async fn upload(&self, token: &str, work: &str, name: &str, bytes: Vec<u8>) -> (StatusCode, Value) {
        let request = Request::builder().method("POST").uri(format!("{API}/works/{work}/sources?name={name}"));
        let request = request.header("host", &self.host).header("content-type", "application/pdf");
        let request = request.header("authorization", format!("Bearer {token}"));
        let answer = self.app.clone().oneshot(request.body(Body::from(bytes)).unwrap()).await.unwrap();
        let status = answer.status();
        let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// Puts bytes at a path of the server.
    pub async fn put_bytes(&self, path: &str, token: &str, bytes: &[u8]) -> StatusCode {
        let request = Request::builder().method("PUT").uri(path).header("host", &self.host);
        let request = request.header("authorization", format!("Bearer {token}"));
        self.app.clone().oneshot(request.body(Body::from(bytes.to_vec())).unwrap()).await.unwrap().status()
    }

    /// What is at a path of the API that is no JSON.
    pub async fn file(&self, path: &str, token: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
        let answer = self.answer("GET", &format!("{API}{path}"), token, Value::Null).await;
        let (parts, body) = answer.into_parts();
        (parts.status, parts.headers, axum::body::to_bytes(body, usize::MAX).await.unwrap().into())
    }

    /// Adds something, and gives its id.
    pub async fn add(&self, path: &str, token: &str, new: Value) -> String {
        let (status, answer) = self.api("POST", path, token, new).await;
        assert_eq!(status, StatusCode::CREATED, "{answer}");
        answer["id"].as_str().unwrap().to_owned()
    }
}

/// How many documents there are for whoever asks, and how many in the bin.
pub type Counted = Box<dyn Fn() -> (usize, usize) + Send + Sync>;

fn count(workspace: &Workspace) -> (usize, usize) {
    let space = workspace.spaces().unwrap()[0].id.clone();
    (workspace.documents(&space).unwrap().len(), workspace.trashed(&space).unwrap().len())
}

/// Tests what one person does by themselves: on one device, and on a server if there is a PostgreSQL. `test` gets the
/// token of someone who may do everything.
pub async fn everywhere(test: impl AsyncFn(&Client, &str, &Counted)) {
    let alone = Alone::new().await;
    let workspace = alone.local.workspace();
    let counted: Counted = Box::new(move || tokio::task::block_in_place(|| count(&workspace.lock().unwrap())));
    test(&alone.client, &alone.token, &counted).await;
    drop(counted);
    alone.end().await;

    let Some(place) = Place::new().await else { return };
    let running = place.server().await;
    let ada = running.with_library().await;
    let counted = running.counted("ada@one.example").await;
    test(&running, &ada, &counted).await;
    drop(counted);
    running.server.stop().await.unwrap();
    place.remove().await;
}

/// What the app starts the program with.
pub const SECRET: &str = "5ec4e7";

/// A library on one device, for one person.
pub struct Alone {
    pub local: Local,
    pub client: Client,
    pub token: String,
    pub folder: PathBuf,
}

impl Alone {
    pub async fn new() -> Self {
        Self::at(std::env::temp_dir().join(format!("notenwart-alone-{}", Uuid::new_v4().simple()))).await
    }

    pub async fn at(folder: PathBuf) -> Self {
        let local = Local::open(Self::start(&folder), Reader::text_layer(), |_| {}).await.unwrap();
        let client = Client { app: local.app.clone(), host: "127.0.0.1:8049".into() };
        let (status, session) = client.api("POST", "/local/session", "", json!({ "secret": SECRET })).await;
        assert_eq!(status, StatusCode::OK, "{session}");
        Self { local, client, token: session["token"].as_str().unwrap().into(), folder }
    }

    pub fn start(folder: &Path) -> Start {
        Start {
            folder: folder.to_owned(),
            key: Key::Given([7; 32]),
            name: Some("Ada".into()),
            library: Some(("Mine".into(), Language::German)),
            secret: Some(SECRET.into()),
        }
    }

    /// Ends it; the folder stays.
    pub async fn close(self) -> PathBuf {
        self.local.end().await;
        self.folder
    }

    pub async fn end(self) {
        std::fs::remove_dir_all(self.close().await).unwrap();
    }
}

/// Whether an answer is a refusal with this code.
pub fn refused(answer: &(StatusCode, Value), status: StatusCode, code: &str) {
    assert_eq!((answer.0, &answer.1["code"]), (status, &json!(code)), "{}", answer.1);
}

/// A PDF whose page n is 100·n wide.
pub fn sample_pdf(pages: u32) -> Vec<u8> {
    let mut document = Document::with_version("1.7");
    let root = document.new_object_id();
    let mut kids = Vec::new();
    for n in 1..=pages {
        let content = document.add_object(Stream::new(dictionary! {}, b"10 10 50 50 re f".to_vec()));
        kids.push(Object::Reference(document.add_object(dictionary! {
            "Type" => "Page", "Parent" => root, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), (100 * i64::from(n)).into(), 800.into()],
        })));
    }
    let count = i64::from(pages);
    document.objects.insert(root, dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }.into());
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    document.trailer.set("Root", catalog);
    let mut out = Vec::new();
    document.save_to(&mut out).unwrap();
    out
}

/// How wide the pages of a PDF are.
pub fn page_widths(bytes: &[u8]) -> Vec<i64> {
    let document = Document::load_mem(bytes).unwrap();
    let width = |page| {
        let size = document.get_dictionary(page).unwrap().get(b"MediaBox").unwrap();
        size.as_array().unwrap()[2].as_i64().unwrap()
    };
    document.get_pages().into_values().map(width).collect()
}

pub async fn until(what: &str, mut done: impl AsyncFnMut() -> bool) {
    for _ in 0..300 {
        if done().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("{what} did not happen in time");
}

/// A PDF with one A4 page for each entry, with its lines of text at (x, y from the top, size) in points.
pub fn pages_with_text(pages: &[&[(f32, f32, f32, &str)]]) -> Vec<u8> {
    let mut document = Document::with_version("1.7");
    let root = document.new_object_id();
    let font = document.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
    });
    let mut kids = Vec::new();
    for lines in pages {
        let mut content = Vec::new();
        for (x, y, size, text) in *lines {
            content.extend(format!("BT /F1 {size} Tf {x} {} Td (", 842.0 - y).bytes());
            // WinAnsi agrees with Latin-1 for the letters used here.
            content.extend(text.chars().map(|c| u8::try_from(c).unwrap()));
            content.extend(b") Tj ET\n");
        }
        let content = document.add_object(Stream::new(dictionary! {}, content));
        kids.push(Object::Reference(document.add_object(dictionary! {
            "Type" => "Page", "Parent" => root, "Contents" => content,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        })));
    }
    let count = i64::try_from(kids.len()).unwrap();
    document.objects.insert(root, dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }.into());
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    document.trailer.set("Root", catalog);
    let mut out = Vec::new();
    document.save_to(&mut out).unwrap();
    out
}

/// A second of silence, as WAV.
pub fn silence(sample: u8) -> Vec<u8> {
    let data = vec![sample; 8000];
    let mut wav = b"RIFF".to_vec();
    wav.extend(u32::try_from(36 + data.len()).unwrap().to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data");
    wav.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    wav.extend(data);
    wav
}
