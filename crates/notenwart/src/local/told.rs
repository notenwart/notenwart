// SPDX-License-Identifier: AGPL-3.0-or-later
//! What `notenwart local` says and hears: to a person at a terminal, or to the app that started it (`--app`). The app writes
//! one line of JSON to the standard input, and closes it for the program to stop – as it is closed, too, if the app
//! dies. It reads one line of JSON for each state from the standard output. The log is on the standard error.

use std::{
    io::{self, BufRead, IsTerminal, Write},
    path::PathBuf,
    time::Duration,
};

use aktujo_service::Reader;
use kernoid_codec::base64::hex;
use kernoid_runtime::logging::{Filter, LogFormat, Logger};
use notenwart_core::Language;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};
use tokio_util::sync::CancellationToken;

use super::{Code, Failed, Key, Local, PORT, Start, Step, listen};

/// How long a link printed in a terminal works: it may have to be copied.
const COPIED: Duration = Duration::from_mins(10);

/// The arguments of `notenwart local`.
#[derive(Debug)]
pub struct Options {
    /// The data folder; without it, the usual place for the data of programs.
    pub folder: Option<PathBuf>,
    pub port: Option<u16>,
    pub key_file: Option<PathBuf>,
    pub name: Option<String>,
    /// Whether an app started it.
    pub app: bool,
}

/// The first line of an app.
#[derive(Deserialize)]
struct Greeting {
    /// What its sessions are given for: good for this start alone.
    secret: String,
    /// The key of the folder, if the app keeps it: the same at every start.
    key: Option<String>,
    name: Option<String>,
    /// Sets the library up with this name, if it is not yet.
    library: Option<String>,
    /// That of the library and its instruments: `en`, `de` or `pl`.
    language: Option<String>,
}

/// Runs the library of this device until it is told to stop.
pub async fn run(options: Options) -> Result<(), Failed> {
    let app = options.app;
    let result = run_for(options).await;
    if let Err(failed) = &result
        && app
    {
        say(&json!({ "state": "failed", "code": failed.code, "message": failed.message }));
    }
    result
}

async fn run_for(options: Options) -> Result<(), Failed> {
    let filter = Filter::from_setting_or_env(if options.app { None } else { Some("warn") }).map_err(Failed::other)?;
    Logger::new(filter, LogFormat::Text, io::stderr()).install().map_err(Failed::other)?;
    let shutdown = CancellationToken::new();
    let told = shutdown.clone();
    tokio::spawn(async move {
        kernoid_runtime::serve::shutdown_signal().await;
        told.cancel();
    });
    if options.app { for_app(options, shutdown).await } else { for_person(options, shutdown).await }
}

async fn for_app(options: Options, shutdown: CancellationToken) -> Result<(), Failed> {
    say(&json!({ "state": "starting" }));
    let greeting = greeting(shutdown.clone()).await?;
    // Short, it could be guessed.
    if secret(&greeting.secret).is_none() {
        return Err(Failed::other("`secret` has to be 64 hexadecimal digits"));
    }
    let key = match (&greeting.key, options.key_file) {
        (Some(key), _) => {
            let key = secret(key);
            Key::Given(key.ok_or_else(|| Failed::new(Code::Key, "`key` has to be 64 hexadecimal digits".into()))?)
        }
        (None, Some(file)) => Key::File(file),
        (None, None) => Key::System,
    };
    let language = match greeting.language.as_deref() {
        Some(code) => Language::of_code(code).ok_or_else(|| Failed::other("`language` has to be en, de or pl"))?,
        None => Language::English,
    };
    let listener = listen(options.port.unwrap_or(PORT)).await?;
    let start = Start {
        folder: folder(options.folder)?,
        key,
        name: greeting.name.or(options.name),
        library: greeting.library.map(|name| (name, language)),
        secret: Some(greeting.secret),
    };
    let step = |step| match step {
        Step::KeyStore => say(&json!({ "state": "waiting", "for": "key_store" })),
        Step::Migrating => say(&json!({ "state": "migrating" })),
    };
    let local = Local::open(start, reader()?, step).await?;
    let port = listener.local_addr().map_err(Failed::other)?.port();
    say(&json!({ "state": "ready", "port": port, "version": env!("CARGO_PKG_VERSION") }));
    local.serve(listener, shutdown).await.map_err(Failed::other)
}

async fn for_person(options: Options, shutdown: CancellationToken) -> Result<(), Failed> {
    let listener = listen(options.port.unwrap_or(PORT)).await?;
    let folder = folder(options.folder)?;
    let key = options.key_file.map_or(Key::System, Key::File);
    let start = Start { folder: folder.clone(), key, name: options.name, library: None, secret: None };
    let step = |step| match step {
        Step::KeyStore => println!("Asking the key store of the system for the key of the library …"),
        Step::Migrating => println!("Bringing the library up to date …"),
    };
    let local = Local::open(start, reader()?, step).await?;
    let address = format!("http://{}", listener.local_addr().map_err(Failed::other)?);
    let access = local.access.clone();
    let link = move || access.link_for(COPIED).map(|path| format!("{address}{path}"));
    println!("The library in {} is open. Open it in a browser of this computer:\n", folder.display());
    println!("  {}\n", link().map_err(Failed::other)?);
    println!("The link works once, within ten minutes. Ctrl+C ends the program.");
    if io::stdin().is_terminal() {
        println!("Enter shows a new link.");
        let mut lines = lines();
        tokio::spawn(async move {
            while lines.recv().await.is_some() {
                match link() {
                    Ok(link) => println!("  {link}\n"),
                    Err(error) => eprintln!("notenwart: {error}"),
                }
            }
        });
    }
    local.serve(listener, shutdown).await.map_err(Failed::other)
}

fn reader() -> Result<Reader, Failed> {
    Reader::builtin().map_err(Failed::other)
}

/// The folder asked for, or `notenwart` where programs keep their data.
fn folder(asked: Option<PathBuf>) -> Result<PathBuf, Failed> {
    let usual = || aktujo_service::default_folder().map(|aktujo| aktujo.with_file_name("notenwart"));
    asked.or_else(usual).ok_or_else(|| Failed::new(Code::Folder, "say which folder: --dir".into()))
}

fn secret(text: &str) -> Option<[u8; 32]> {
    let mut secret = [0; 32];
    hex::decode_to_slice(text, &mut secret).is_ok().then_some(secret)
}

/// One state, for the app.
fn say(state: &Value) {
    let mut out = io::stdout().lock();
    // Whoever read it may be gone; then the input is closed, too.
    let _ = writeln!(out, "{state}").and_then(|()| out.flush());
}

/// The first line of the app; once it closes the input, `shutdown`.
async fn greeting(shutdown: CancellationToken) -> Result<Greeting, Failed> {
    let (first, said) = oneshot::channel();
    let mut lines = lines();
    tokio::spawn(async move {
        if let Some(line) = lines.recv().await {
            let _ = first.send(line);
            while lines.recv().await.is_some() {}
        }
        shutdown.cancel();
    });
    let line = said.await.map_err(|_| Failed::other("the standard input ended before its first line"))?;
    // Not what the line says: there are secrets in it.
    serde_json::from_str(&line).map_err(|_| Failed::other("the first line is not what an app says"))
}

/// The lines of the standard input. A thread of their own reads them, for which nobody waits at the end.
fn lines() -> mpsc::Receiver<String> {
    let (send, lines) = mpsc::channel(1);
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else { return };
            if send.blocking_send(line).is_err() {
                return;
            }
        }
    });
    lines
}
