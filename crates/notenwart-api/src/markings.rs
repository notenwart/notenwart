// SPDX-License-Identifier: AGPL-3.0-or-later
//! What is written on parts.

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    response::Response,
    routing::{get, put},
};
use notenwart_service::{Caller, Service};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::{
    Body,
    answers::Answer,
    asked::Asked,
    at,
    views::{LayerView, NewMarkings, Problem},
    works::{Download, pdf},
};

/// The most one writes on one part, in bytes.
const MARKINGS: usize = 8 * 1024 * 1024;

pub(crate) fn quick() -> Router<Service> {
    let limit = || DefaultBodyLimit::max(MARKINGS);
    Router::new()
        .route(&at("/parts/{part}/markings"), get(markings).put(write).layer(limit()))
        .route(&at("/parts/{part}/markings/{ensemble}"), put(write_shared).layer(limit()))
        .route(&at("/parts/{part}/marked"), get(marked))
}

/// What is written on a part, for whoever sees it: one's own first, then for each ensemble one sees it through.
#[utoipa::path(get, path = "/notenwart/api/v1/parts/{part}/markings", tag = "works",
    params(("part" = Uuid, Path, description = "the part")),
    responses((status = 200, body = Vec<LayerView>), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn markings(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(part): Path<Uuid>,
) -> Answer<Json<Vec<LayerView>>> {
    Ok(Json(service.markings(&caller, part).await?.into_iter().map(Into::into).collect()))
}

/// Writes on a part for oneself. If it was changed since – on another device –, nothing is written: `changed`.
#[utoipa::path(put, path = "/notenwart/api/v1/parts/{part}/markings", tag = "works", request_body = NewMarkings,
    params(("part" = Uuid, Path, description = "the part")),
    responses((status = 200, body = LayerView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn write(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(part): Path<Uuid>,
    body: Body<NewMarkings>,
) -> Answer<Json<LayerView>> {
    written(&service, &caller, part, None, body).await
}

/// Writes on a part for everyone who plays it in an ensemble, for the roles admin and library and whoever leads it. If it
/// was changed since, nothing is written: `changed`.
#[utoipa::path(put, path = "/notenwart/api/v1/parts/{part}/markings/{ensemble}", tag = "works",
    request_body = NewMarkings,
    params(("part" = Uuid, Path, description = "the part"), ("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 200, body = LayerView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn write_shared(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path((part, ensemble)): Path<(Uuid, Uuid)>,
    body: Body<NewMarkings>,
) -> Answer<Json<LayerView>> {
    written(&service, &caller, part, Some(ensemble), body).await
}

async fn written(
    service: &Service,
    caller: &Caller,
    part: Uuid,
    ensemble: Option<Uuid>,
    body: Body<NewMarkings>,
) -> Answer<Json<LayerView>> {
    let Json(mut new) = body?;
    let since = new.since.take();
    Ok(Json(service.write(caller, part, ensemble, new.pages(), since.as_deref()).await?.into()))
}

/// Which of the markings.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct Which {
    /// One's own; they are if this is missing.
    own: Option<bool>,
    /// Those for the ensembles; they are if this is missing.
    shared: Option<bool>,
}

/// The PDF of a part with what is written on it, for printing.
#[utoipa::path(get, path = "/notenwart/api/v1/parts/{part}/marked", tag = "works",
    params(("part" = Uuid, Path, description = "the part"), Which, Download),
    responses((status = 200, content_type = "application/pdf", body = Vec<u8>), (status = 403, body = Problem),
        (status = 404, body = Problem), (status = 409, body = Problem)))]
pub(crate) async fn marked(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(part): Path<Uuid>,
    Query(which): Query<Which>,
    Query(download): Query<Download>,
) -> Answer<Response> {
    let (own, shared) = (which.own.unwrap_or(true), which.shared.unwrap_or(true));
    Ok(pdf(service.marked_file(&caller, part, own, shared).await?, download))
}
