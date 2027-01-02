// SPDX-License-Identifier: AGPL-3.0-or-later
//! The HTTP API of notenwart, below [`PATH`]. Who asks is found out by aktujo's server, over the session of kernoid or a
//! token of it; what they may do is decided in `notenwart-service`. The description, `api/openapi.json`, is made from
//! this code.

mod answers;
mod asked;
mod guests;
mod loans;
pub mod local;
mod logos;
mod markings;
mod moving;
mod music;
mod programmes;
mod recordings;
mod system;
mod views;
mod works;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State, rejection::JsonRejection},
    http::StatusCode,
    routing::{get, patch, post},
};
use notenwart_service::{Change, Service};
use utoipa::OpenApi;
use uuid::Uuid;

use answers::{Answer, Refused, to_the_end};
use asked::Asked;
use views::{
    AddedPerson, ChangedPeople, ImportResult, ImportedTable, NewLibrary, NewPerson, NewRole, PasswordLink, PersonView,
    Problem, StatusView,
};

/// Where the API is.
pub const PATH: &str = "/notenwart/api/v1";

/// The largest table to import: 2000 rows with long names fit.
const TABLE: usize = 4 * 1024 * 1024;

type Body<T> = Result<Json<T>, JsonRejection>;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "notenwart",
        description = "The sheet music library of an organisation: its people, works, instruments and ensembles.\n\nWho asks \
                       signs in at kernoid: with its session cookie – then every request that changes something carries \
                       the header `kernoid-csrf` – or with a token. An answer below 500 that is no success has a `code` \
                       to go by.",
        license(name = "MIT", identifier = "MIT")
    ),
    paths(
        status, set_up, people, add_person, change_person, remove_person, make_link, change_people, import_people,
        works::works, works::suggestions, works::add_work, works::work, works::change_work, works::remove_work,
        works::upload, works::recognise, works::recognise_source, works::proposals, works::remove_source, works::source_file, works::source_page, works::add_part,
        works::part, works::change_part, works::remove_part, works::part_file, music::instruments, music::add_instrument,
        music::change_instrument, music::remove_instrument, music::merge_instrument, music::families,
        music::add_family, music::change_family, music::remove_family, music::ensembles, music::add_ensemble,
        music::ensemble, music::change_ensemble, music::remove_ensemble, music::candidates, music::put_member,
        music::remove_member, music::give_works, music::take_work, music::music, music::grants, music::grant,
        music::take_back, logos::change_library, logos::library_logo, logos::set_library_logo,
        logos::remove_library_logo, logos::ensemble_logo, logos::set_ensemble_logo, logos::remove_ensemble_logo,
        logos::set_look, programmes::programme, programmes::add_programme, programmes::change_programme,
        programmes::remove_programme, programmes::set_items, markings::markings, markings::write,
        markings::write_shared, markings::marked, recordings::recordings, recordings::add_recording,
        recordings::change_recording, recordings::remove_recording, recordings::recording_file, loans::loans, loans::work_loans, loans::borrowed, loans::lend, loans::change_loan,
        loans::remove_loan, guests::guest_links, guests::add_guest_link, guests::revoke_guest_link, guests::guest,
        guests::guest_file, system::system, system::tick, system::try_notice, local::session, local::browser, local::open,
        moving::export_library, moving::import_library, moving::add_library_file
    ),
    tags(
        (name = "library", description = "The library of the organisation and who asks"),
        (name = "people", description = "Who is in the library"),
        (name = "works", description = "Works, their files and the parts cut from them"),
        (name = "recordings", description = "Recordings of works, to listen to and to practise with"),
        (name = "guests", description = "Links to parts for people without an account"),
        (name = "loans", description = "Printed parts lent from the archive"),
        (name = "instruments", description = "The instruments and their families"),
        (name = "ensembles", description = "Ensembles, who is in them and what they play"),
        (name = "local", description = "notenwart on one device (`notenwart local`), for one person without an account")
    )
)]
struct Description;

/// The description of the API.
pub fn openapi() -> String {
    let mut description = Description::openapi();
    description.info.version = env!("CARGO_PKG_VERSION").into();
    let mut json = description.to_pretty_json().unwrap_or_default();
    json.push('\n');
    json
}

/// The routes as [`aktujo_server::Server::router_with`] takes them: those answered soon, and those that take their time.
pub fn routes(service: Service) -> (Router, Router) {
    let largest_upload = service.largest_upload();
    let quick = Router::new()
        .route(&at("/openapi.json"), get(async || ([("content-type", "application/json")], openapi())))
        .route(&at("/status"), get(status))
        .route(&at("/library"), post(set_up))
        .route(&at("/people"), get(people).post(add_person))
        .route(&at("/people/{account}"), patch(change_person).delete(remove_person))
        .route(&at("/people/{account}/link"), post(make_link))
        .route(&at("/people/changes"), post(change_people))
        .merge(works::quick())
        .merge(music::quick())
        .merge(logos::quick())
        .merge(programmes::quick())
        .merge(markings::quick())
        .merge(loans::quick())
        .merge(guests::quick())
        .merge(system::quick())
        .with_state(service.clone());
    let transfers = Router::new()
        .route(&at("/people/import"), post(import_people).layer(DefaultBodyLimit::max(TABLE)))
        .merge(works::transfers(largest_upload))
        .merge(guests::transfers())
        .merge(recordings::transfers(largest_upload))
        .merge(moving::transfers(largest_upload))
        .with_state(service);
    (quick, transfers)
}

/// What there is on one device alone.
pub fn on_device(service: Service) -> Router {
    moving::on_device().with_state(service)
}

fn at(path: &str) -> String {
    format!("{PATH}{path}")
}

/// Who asks, and whether the organisation has a library they are in.
#[utoipa::path(get, path = "/notenwart/api/v1/status", tag = "library",
    responses((status = 200, body = StatusView), (status = 401)))]
async fn status(State(service): State<Service>, Asked(caller): Asked) -> Answer<Json<StatusView>> {
    Ok(Json(service.status(&caller).await?.into()))
}

/// Sets up the library of the organisation, for an administrator of it, who becomes its first admin.
#[utoipa::path(post, path = "/notenwart/api/v1/library", tag = "library", request_body = NewLibrary,
    responses((status = 204), (status = 403, body = Problem), (status = 409, body = Problem),
        (status = 422, body = Problem)))]
async fn set_up(State(service): State<Service>, Asked(caller): Asked, body: Body<NewLibrary>) -> Answer<StatusCode> {
    let Json(new) = body?;
    to_the_end(async move { service.set_up(&caller, &new.name, new.language.into()).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Everyone in the library, for the roles admin and library.
#[utoipa::path(get, path = "/notenwart/api/v1/people", tag = "people",
    responses((status = 200, body = Vec<PersonView>), (status = 403, body = Problem)))]
async fn people(State(service): State<Service>, Asked(caller): Asked) -> Answer<Json<Vec<PersonView>>> {
    Ok(Json(service.people(&caller).await?.into_iter().map(Into::into).collect()))
}

/// Adds someone, for an admin. Without an account of this address in the organisation one is made; the answer then has the
/// link where they choose their password.
#[utoipa::path(post, path = "/notenwart/api/v1/people", tag = "people", request_body = NewPerson,
    responses((status = 201, body = AddedPerson), (status = 403, body = Problem), (status = 409, body = Problem),
        (status = 422, body = Problem)))]
async fn add_person(
    State(service): State<Service>,
    Asked(caller): Asked,
    body: Body<NewPerson>,
) -> Answer<(StatusCode, Json<AddedPerson>)> {
    let Json(new) = body?;
    let added = to_the_end(async move { service.add_person(&caller, new.into()).await }).await?;
    Ok((StatusCode::CREATED, Json(added.into())))
}

/// Gives someone another role, for an admin.
#[utoipa::path(patch, path = "/notenwart/api/v1/people/{account}", tag = "people", request_body = NewRole,
    params(("account" = Uuid, Path, description = "their account")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem)))]
async fn change_person(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(account): Path<Uuid>,
    body: Body<NewRole>,
) -> Answer<StatusCode> {
    let Json(new) = body?;
    to_the_end(async move { service.change_people(&caller, &[account], Change::Role(new.role.into())).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Takes someone out of the library and its ensembles, for an admin. Their account stays.
#[utoipa::path(delete, path = "/notenwart/api/v1/people/{account}", tag = "people",
    params(("account" = Uuid, Path, description = "their account")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem)))]
async fn remove_person(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(account): Path<Uuid>,
) -> Answer<StatusCode> {
    to_the_end(async move { service.change_people(&caller, &[account], Change::Remove).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Makes a link with which someone chooses their password, once; one made before does not work any more. For an admin;
/// if they have signed in before, for one who may manage the organisation's accounts, and has every right they have.
#[utoipa::path(post, path = "/notenwart/api/v1/people/{account}/link", tag = "people",
    params(("account" = Uuid, Path, description = "their account")),
    responses((status = 200, body = PasswordLink), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
async fn make_link(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(account): Path<Uuid>,
) -> Answer<Json<PasswordLink>> {
    Ok(Json(service.link(&caller, account).await?.into()))
}

/// Changes people of the library, all of them or none, for the roles admin and library; roles and who is in the library are
/// an admin's.
#[utoipa::path(post, path = "/notenwart/api/v1/people/changes", tag = "people", request_body = ChangedPeople,
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem), (status = 422, body = Problem)))]
async fn change_people(
    State(service): State<Service>,
    Asked(caller): Asked,
    body: Body<ChangedPeople>,
) -> Answer<StatusCode> {
    let Json(ChangedPeople { people, change }) = body?;
    to_the_end(async move { service.change_people(&caller, &people, change.into()).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Imports people with their ensembles and instruments from a table, for an admin. With a problem in any row nothing is
/// done; with `trial` nothing is done either way. What is there already stays as it is.
#[utoipa::path(post, path = "/notenwart/api/v1/people/import", tag = "people", request_body = ImportedTable,
    responses((status = 200, body = ImportResult), (status = 403, body = Problem), (status = 422, body = Problem)))]
async fn import_people(
    State(service): State<Service>,
    Asked(caller): Asked,
    body: Body<ImportedTable>,
) -> Answer<Json<ImportResult>> {
    let Json(table) = body?;
    let rows: Vec<_> = table.rows.into_iter().map(Into::into).collect();
    let imported = to_the_end(async move { service.import(&caller, &rows, table.trial).await }).await?;
    Ok(Json(imported.into()))
}

impl From<JsonRejection> for Refused {
    fn from(rejection: JsonRejection) -> Self {
        Refused::new(rejection.status(), "request", rejection.body_text())
    }
}
