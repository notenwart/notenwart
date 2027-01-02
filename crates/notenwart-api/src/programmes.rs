// SPDX-License-Identifier: AGPL-3.0-or-later
//! Concerts of ensembles. An ensemble's own come with it and with one's music.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
};
use notenwart_service::Service;
use uuid::Uuid;

use crate::{
    Body,
    answers::Answer,
    asked::Asked,
    at,
    views::{NewOrder, NewProgramme, Problem, ProgrammeView},
};

pub(crate) fn quick() -> Router<Service> {
    Router::new()
        .route(&at("/ensembles/{ensemble}/programmes"), post(add_programme))
        .route(&at("/programmes/{programme}"), get(programme).put(change_programme).delete(remove_programme))
        .route(&at("/programmes/{programme}/items"), put(set_items))
}

/// A concert, for the roles admin and library and whoever is in the ensemble.
#[utoipa::path(get, path = "/notenwart/api/v1/programmes/{programme}", tag = "ensembles",
    params(("programme" = Uuid, Path, description = "the programme")),
    responses((status = 200, body = ProgrammeView), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn programme(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(programme): Path<Uuid>,
) -> Answer<Json<ProgrammeView>> {
    Ok(Json(service.programme(&caller, programme).await?.into()))
}

/// Adds a concert to an ensemble, for the roles admin and library and whoever leads it.
#[utoipa::path(post, path = "/notenwart/api/v1/ensembles/{ensemble}/programmes", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble")), request_body = NewProgramme,
    responses((status = 201, body = ProgrammeView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn add_programme(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
    body: Body<NewProgramme>,
) -> Answer<(StatusCode, Json<ProgrammeView>)> {
    let Json(new) = body?;
    Ok((StatusCode::CREATED, Json(service.add_programme(&caller, ensemble, new.into()).await?.into())))
}

/// Changes what is known about a concert; what is played stays.
#[utoipa::path(put, path = "/notenwart/api/v1/programmes/{programme}", tag = "ensembles",
    params(("programme" = Uuid, Path, description = "the programme")), request_body = NewProgramme,
    responses((status = 200, body = ProgrammeView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn change_programme(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(programme): Path<Uuid>,
    body: Body<NewProgramme>,
) -> Answer<Json<ProgrammeView>> {
    let Json(changed) = body?;
    Ok(Json(service.change_programme(&caller, programme, changed.into()).await?.into()))
}

/// Deletes a concert; its works stay with the ensemble.
#[utoipa::path(delete, path = "/notenwart/api/v1/programmes/{programme}", tag = "ensembles",
    params(("programme" = Uuid, Path, description = "the programme")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn remove_programme(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(programme): Path<Uuid>,
) -> Answer<StatusCode> {
    service.remove_programme(&caller, programme).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sets everything that is played, in its order. Whoever leads the ensemble adds works of the ensembles they lead, the
/// roles admin and library any.
#[utoipa::path(put, path = "/notenwart/api/v1/programmes/{programme}/items", tag = "ensembles",
    params(("programme" = Uuid, Path, description = "the programme")), request_body = NewOrder,
    responses((status = 200, body = ProgrammeView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn set_items(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(programme): Path<Uuid>,
    body: Body<NewOrder>,
) -> Answer<Json<ProgrammeView>> {
    let Json(order) = body?;
    let entries = order.items.into_iter().map(Into::into).collect();
    Ok(Json(service.set_order(&caller, programme, entries).await?.into()))
}
