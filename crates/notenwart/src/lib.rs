// SPDX-License-Identifier: AGPL-3.0-or-later
//! notenwart put together: aktujo's server with kernoid built in, notenwart's tables, API and web app on it.

mod gate;
mod health;
pub mod local;
mod settings;

use std::{path::Path, sync::Arc};

use aktujo_server::{Accounts, Brand, First, Made, Program, Server, Settings};
use aktujo_service::Reader;
use axum::Router;
use kernoid_accounts::Identity;
use kernoid_runtime::{
    bail, ensure,
    error::{Context, Result},
};
use kernoid_store::events::EventStore;
use notenwart_service::{Filing, Music, Notices, Service, Upkeep};
use tokio_util::sync::CancellationToken;

pub use health::check;
pub use settings::{Config, public_url};

/// Sets up an empty server: its first organisation and the administrator.
pub async fn set_up(settings: &Settings, first: First) -> Result<Made> {
    // Else the organisation would be made, and then the key could not be – and the link is shown only once.
    let folder = settings.key_file.parent().filter(|folder| !folder.as_os_str().is_empty());
    ensure!(
        folder.is_none_or(Path::is_dir),
        "key_file: there is no folder {}",
        folder.unwrap_or(Path::new("")).display()
    );
    Ok(aktujo_server::set_up(settings, first).await?)
}

/// How notenwart looks where people sign in and in the mail they get, in place of kernoid: copies from notenwart/brand.
/// The logos are PNG, as mail shows no SVG.
fn brand() -> Result<Brand> {
    let on_light = include_bytes!("../brand/notenwart-lockup-on-light-1200.png").as_slice();
    let on_dark = include_bytes!("../brand/notenwart-lockup-on-dark-1200.png").as_slice();
    let icon = include_bytes!("../brand/notenwart-icon-512.png").as_slice();
    let brand = Brand::new("notenwart").and_then(|brand| brand.logo(on_light, on_dark)?.icon(icon));
    brand.and_then(|brand| brand.accent("#1d2b45", "#d9a441")).context("the brand")
}

/// Starts the server until `shutdown`, with everything it answers. The program called `aktujo_service::work_apart` first
/// in its `main`.
pub async fn start(config: Config, shutdown: CancellationToken) -> Result<(Server, Router)> {
    start_with(config, Program::new(), Reader::builtin()?, shutdown).await
}

/// As [`start`], on a program that says something already and with a reader of one's own: a test that it does without
/// processes of their own for PDFs, and without reading pictures.
pub async fn start_with(
    config: Config,
    program: Program,
    reader: Reader,
    shutdown: CancellationToken,
) -> Result<(Server, Router)> {
    let Config { server: settings, choices } = config;
    let reader = Arc::new(reader);
    let Accounts::Kernoid(config) = &settings.accounts else { bail!("the accounts are not the server's own") };
    let public_url = settings.public_url.clone();
    let db = notenwart_store::open(&config.database).await.context("notenwart's tables")?;
    // The holder is asked while the server starts already – after a backup was restored –, before its identity is there.
    let mut few = config.database.clone();
    few.max_connections = 2;
    let reading = Identity::new(EventStore::new(kernoid_store::connect(&few).await.context("the accounts")?));
    let (tables, kept, filing) = (db.clone(), db.clone(), Filing::default());
    let (held, notices) = (filing.clone(), Notices::default());
    let telling = notices.clone();
    let program = program
        .brand(brand()?)
        .reader(reader.clone())
        // The library is the one space there is; an administrator sets it up.
        .without_own_spaces()
        .holder(move |organisations| Arc::new(Music::new(tables, reading, organisations.clone())))
        .jobs(move |organisations| Upkeep::new(kept, organisations.clone(), held, telling).handlers())
        .web_app(notenwart_web::PATH);
    let server = Server::start_with(settings, program, shutdown).await?;
    let kernoid = server.kernoid().context("the server has no accounts of its own")?;
    Upkeep::schedule(kernoid.queue()).await.context("the jobs")?;
    if let Some(notify) = kernoid.notify() {
        let home = format!("{public_url}{}", notenwart_web::PATH);
        let schema = few.schema.clone().unwrap_or_else(|| "public".into());
        notices.begin(notify.clone(), schema, home).await.context("the kinds of notices")?;
    }
    let service = Service::new(db, &server, notices, filing, &public_url, reader, choices)
        .context("the server has no accounts of its own")?;
    let (quick, transfers) = notenwart_api::routes(service.clone());
    let quick = quick.merge(notenwart_web::routes()).merge(gate::routes(service));
    let app = gate::before(server.router_with(quick, transfers));
    Ok((server, app))
}

/// Runs the server until the process is told to stop. That it stopped by itself is an error.
pub async fn run(config: Config) -> Result<()> {
    let settings = &config.server;
    if let Accounts::Kernoid(config) = &settings.accounts {
        let filter = kernoid_runtime::logging::Filter::from_setting_or_env(config.log.filter.as_deref())?;
        kernoid_runtime::logging::init(filter, config.log.format, None::<()>)?;
    }
    let told = CancellationToken::new();
    let signal = told.clone();
    tokio::spawn(async move {
        kernoid_runtime::serve::shutdown_signal().await;
        signal.cancel();
    });
    let url = format!("{}{}", settings.public_url, notenwart_web::PATH);
    let (server, app) = start(config, told.child_token()).await?;
    tracing::info!(url, "notenwart is ready");
    serve(server, app, &told).await
}

/// Serves until `told`. The `shutdown` the server was started with is a child of it: the server ends that one itself
/// when it loses the database, and then this is an error, so that whatever watches over the process starts it again.
pub async fn serve(server: Server, app: Router, told: &CancellationToken) -> Result<()> {
    server.serve_app(app).await?;
    if told.is_cancelled() { Ok(()) } else { bail!("the server stopped by itself; its log says why") }
}
