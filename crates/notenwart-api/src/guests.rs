// SPDX-License-Identifier: AGPL-3.0-or-later
//! Links for people without an account. What a guest asks carries what is behind the `#` of their link in the header
//! [`LINK`]: no address has it, and so no log.

use std::net::IpAddr;

use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{delete, get},
};
use kernoid_runtime::serve::forwarded::Client;
use notenwart_service::Service;
use uuid::Uuid;

use crate::{
    Body,
    answers::Answer,
    asked::Asked,
    at,
    views::{GuestLinkView, GuestView, NewGuestLink, NewGuestLinkView, Problem},
    works::{Download, pdf},
};

/// Where the secret of a link comes in.
const LINK: &str = "notenwart-guest-link";

pub(crate) fn quick() -> Router<Service> {
    Router::new()
        .route(&at("/ensembles/{ensemble}/guest-links"), get(guest_links).post(add_guest_link))
        .route(&at("/guest-links/{link}"), delete(revoke_guest_link))
        .route(&at("/guest"), get(guest))
}

pub(crate) fn transfers() -> Router<Service> {
    Router::new().route(&at("/guest/parts/{part}/file"), get(guest_file))
}

/// The links to parts of an ensemble for people without an account, for the roles admin and library and whoever leads it.
#[utoipa::path(get, path = "/notenwart/api/v1/ensembles/{ensemble}/guest-links", tag = "guests",
    params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 200, body = Vec<GuestLinkView>), (status = 403, body = Problem),
        (status = 404, body = Problem)))]
pub(crate) async fn guest_links(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
) -> Answer<Json<Vec<GuestLinkView>>> {
    Ok(Json(service.guest_links(&caller, ensemble).await?.into_iter().map(Into::into).collect()))
}

/// Makes a link to parts of works the ensemble plays. The answer has the link, which nobody can see again.
#[utoipa::path(post, path = "/notenwart/api/v1/ensembles/{ensemble}/guest-links", tag = "guests",
    request_body = NewGuestLink, params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 201, body = NewGuestLinkView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn add_guest_link(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
    body: Body<NewGuestLink>,
) -> Answer<(StatusCode, Json<NewGuestLinkView>)> {
    let Json(new) = body?;
    Ok((StatusCode::CREATED, Json(service.add_guest_link(&caller, ensemble, new.into()).await?.into())))
}

/// Stops a link at once, for whoever may make one.
#[utoipa::path(delete, path = "/notenwart/api/v1/guest-links/{link}", tag = "guests",
    params(("link" = Uuid, Path, description = "the link")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn revoke_guest_link(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(link): Path<Uuid>,
) -> Answer<StatusCode> {
    service.revoke_guest_link(&caller, link).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a link shows, for whoever has it. One that ended or was stopped is as unknown as one that never was, and too many
/// of those stop an address for a while.
#[utoipa::path(get, path = "/notenwart/api/v1/guest", tag = "guests",
    params(("notenwart-guest-link" = String, Header, description = "what is behind the `#` of the link")),
    responses((status = 200, body = GuestView), (status = 404, body = Problem), (status = 429, body = Problem)))]
pub(crate) async fn guest(
    State(service): State<Service>,
    client: Option<Extension<Client>>,
    headers: HeaderMap,
) -> Answer<Response> {
    let view: GuestView = service.guest(secret(&headers), address(client)).await?.into();
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(view)).into_response())
}

/// The PDF of a part a link names.
#[utoipa::path(get, path = "/notenwart/api/v1/guest/parts/{part}/file", tag = "guests",
    params(("part" = Uuid, Path, description = "the part"),
        ("notenwart-guest-link" = String, Header, description = "what is behind the `#` of the link")),
    responses((status = 200, content_type = "application/pdf", body = Vec<u8>), (status = 404, body = Problem),
        (status = 409, body = Problem), (status = 429, body = Problem)))]
pub(crate) async fn guest_file(
    State(service): State<Service>,
    client: Option<Extension<Client>>,
    Path(part): Path<Uuid>,
    headers: HeaderMap,
) -> Answer<Response> {
    let file = service.guest_file(secret(&headers), address(client), part).await?;
    let mut answer = pdf(file, Download::default());
    answer.headers_mut().insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    Ok(answer)
}

fn secret(headers: &HeaderMap) -> &str {
    headers.get(LINK).and_then(|secret| secret.to_str().ok()).unwrap_or_default()
}

fn address(client: Option<Extension<Client>>) -> Option<IpAddr> {
    client.map(|Extension(client)| client.address)
}
