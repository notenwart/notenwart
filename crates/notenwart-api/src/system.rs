// SPDX-License-Identifier: AGPL-3.0-or-later
//! What this server can do and the steps of setting a library up, for admins.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
};
use notenwart_service::Service;

use crate::{
    Body,
    answers::Answer,
    asked::Asked,
    at,
    views::{Problem, StepDone, StepName, SystemView},
};

pub(crate) fn quick() -> Router<Service> {
    Router::new()
        .route(&at("/system"), get(system))
        .route(&at("/system/steps/{step}"), put(tick))
        .route(&at("/system/notice"), post(try_notice))
}

/// The server's version and abilities, how much the library holds, and the steps of setting it up. For an admin.
#[utoipa::path(get, path = "/notenwart/api/v1/system", tag = "library",
    responses((status = 200, body = SystemView), (status = 403, body = Problem)))]
pub(crate) async fn system(State(service): State<Service>, Asked(caller): Asked) -> Answer<Json<SystemView>> {
    Ok(Json(service.system(&caller).await?.into()))
}

/// Ticks a step that cannot be seen from the data, or takes the tick away. For an admin.
#[utoipa::path(put, path = "/notenwart/api/v1/system/steps/{step}", tag = "library", request_body = StepDone,
    params(("step" = StepName, Path, description = "the step")),
    responses((status = 204), (status = 403, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn tick(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(step): Path<StepName>,
    body: Body<StepDone>,
) -> Answer<StatusCode> {
    let Json(StepDone { done }) = body?;
    service.tick(&caller, step.into(), done).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sends whoever asks, an admin, a notice on every way they chose for their account.
#[utoipa::path(post, path = "/notenwart/api/v1/system/notice", tag = "library",
    responses((status = 204), (status = 403, body = Problem)))]
pub(crate) async fn try_notice(State(service): State<Service>, Asked(caller): Asked) -> Answer<StatusCode> {
    service.try_notice(&caller).await?;
    Ok(StatusCode::NO_CONTENT)
}
