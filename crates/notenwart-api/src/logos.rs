// SPDX-License-Identifier: AGPL-3.0-or-later
//! How the library and its ensembles look.

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, put},
};
use notenwart_service::{Caller, Service, core::looks::LOGO};
use uuid::Uuid;

use crate::{
    Body,
    answers::Answer,
    asked::Asked,
    at,
    views::{ChangedLibrary, EnsembleView, NewLook, Problem},
};

pub(crate) fn quick() -> Router<Service> {
    let limit = || DefaultBodyLimit::max(LOGO);
    Router::new()
        .route(&at("/library"), patch(change_library))
        .route(&at("/library/logo"), get(library_logo).put(set_library_logo).delete(remove_library_logo).layer(limit()))
        .route(
            &at("/ensembles/{ensemble}/logo"),
            get(ensemble_logo).put(set_ensemble_logo).delete(remove_ensemble_logo).layer(limit()),
        )
        .route(&at("/ensembles/{ensemble}/look"), put(set_look))
}

/// Changes the library, for an admin.
#[utoipa::path(patch, path = "/notenwart/api/v1/library", tag = "library", request_body = ChangedLibrary,
    responses((status = 204), (status = 403, body = Problem)))]
pub(crate) async fn change_library(
    State(service): State<Service>,
    Asked(caller): Asked,
    body: Body<ChangedLibrary>,
) -> Answer<StatusCode> {
    let Json(changed) = body?;
    service.show_pictures(&caller, changed.pictures).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The library's logo, for everyone in it.
#[utoipa::path(get, path = "/notenwart/api/v1/library/logo", tag = "library",
    params(("v" = Option<String>, Query, description = "its version, so that a cache tells one from the next")),
    responses((status = 200, content_type = "image/*", body = Vec<u8>), (status = 403, body = Problem),
        (status = 404, body = Problem)))]
pub(crate) async fn library_logo(State(service): State<Service>, Asked(caller): Asked) -> Answer<Response> {
    logo(&service, &caller, None).await
}

/// Sets the library's logo, for an admin: a PNG, JPEG or WebP of at most 1 MiB.
#[utoipa::path(put, path = "/notenwart/api/v1/library/logo", tag = "library",
    request_body(content = Vec<u8>, content_type = "image/*"),
    responses((status = 204), (status = 403, body = Problem), (status = 413), (status = 422, body = Problem)))]
pub(crate) async fn set_library_logo(
    State(service): State<Service>,
    Asked(caller): Asked,
    bytes: Bytes,
) -> Answer<StatusCode> {
    service.set_logo(&caller, None, Some(&bytes)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/notenwart/api/v1/library/logo", tag = "library",
    responses((status = 204), (status = 403, body = Problem)))]
pub(crate) async fn remove_library_logo(State(service): State<Service>, Asked(caller): Asked) -> Answer<StatusCode> {
    service.set_logo(&caller, None, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// An ensemble's logo, for the staff and whoever is in it.
#[utoipa::path(get, path = "/notenwart/api/v1/ensembles/{ensemble}/logo", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble"),
        ("v" = Option<String>, Query, description = "its version, so that a cache tells one from the next")),
    responses((status = 200, content_type = "image/*", body = Vec<u8>), (status = 403, body = Problem),
        (status = 404, body = Problem)))]
pub(crate) async fn ensemble_logo(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
) -> Answer<Response> {
    logo(&service, &caller, Some(ensemble)).await
}

/// Sets an ensemble's logo, for the roles admin and library and whoever leads it: a PNG, JPEG or WebP of at most 1 MiB.
#[utoipa::path(put, path = "/notenwart/api/v1/ensembles/{ensemble}/logo", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble")),
    request_body(content = Vec<u8>, content_type = "image/*"),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem), (status = 413),
        (status = 422, body = Problem)))]
pub(crate) async fn set_ensemble_logo(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
    bytes: Bytes,
) -> Answer<StatusCode> {
    service.set_logo(&caller, Some(ensemble), Some(&bytes)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(delete, path = "/notenwart/api/v1/ensembles/{ensemble}/logo", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn remove_ensemble_logo(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
) -> Answer<StatusCode> {
    service.set_logo(&caller, Some(ensemble), None).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Gives an ensemble a symbol and a colour, for the roles admin and library and whoever leads it. A logo comes before
/// both.
#[utoipa::path(put, path = "/notenwart/api/v1/ensembles/{ensemble}/look", tag = "ensembles", request_body = NewLook,
    params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 200, body = EnsembleView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn set_look(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
    body: Body<NewLook>,
) -> Answer<Json<EnsembleView>> {
    let Json(look) = body?;
    Ok(Json(service.set_look(&caller, ensemble, look.symbol.as_deref(), look.colour.as_deref()).await?.into()))
}

async fn logo(service: &Service, caller: &Caller, ensemble: Option<Uuid>) -> Answer<Response> {
    let logo = service.logo(caller, ensemble).await?;
    let headers = [
        (header::CONTENT_TYPE, logo.media_type),
        (header::ETAG, format!("\"{}\"", logo.version)),
        (header::CACHE_CONTROL, "private, max-age=86400".into()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
        (header::CONTENT_SECURITY_POLICY, "default-src 'none'; sandbox".into()),
    ];
    Ok((headers, logo.bytes).into_response())
}
