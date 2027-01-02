// SPDX-License-Identifier: AGPL-3.0-or-later
//! Printed parts lent from the archive.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, put},
};
use notenwart_service::Service;
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::{
    Body,
    answers::Answer,
    asked::Asked,
    at,
    views::{LoanView, NewLoan, Problem},
};

pub(crate) fn quick() -> Router<Service> {
    Router::new()
        .route(&at("/loans"), get(loans))
        .route(&at("/loans/{loan}"), put(change_loan).delete(remove_loan))
        .route(&at("/works/{work}/loans"), get(work_loans).post(lend))
        .route(&at("/music/loans"), get(borrowed))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct Which {
    /// Those returned, too.
    #[serde(default)]
    returned: bool,
}

/// What is lent, the longest out first, for the roles admin and library.
#[utoipa::path(get, path = "/notenwart/api/v1/loans", tag = "loans", params(Which),
    responses((status = 200, body = Vec<LoanView>), (status = 403, body = Problem)))]
pub(crate) async fn loans(
    State(service): State<Service>,
    Asked(caller): Asked,
    Query(Which { returned }): Query<Which>,
) -> Answer<Json<Vec<LoanView>>> {
    Ok(Json(service.loans(&caller, None, returned).await?.into_iter().map(Into::into).collect()))
}

/// Every loan of a work, returned ones last, for the roles admin and library.
#[utoipa::path(get, path = "/notenwart/api/v1/works/{work}/loans", tag = "loans",
    params(("work" = Uuid, Path, description = "the work")),
    responses((status = 200, body = Vec<LoanView>), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn work_loans(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(work): Path<Uuid>,
) -> Answer<Json<Vec<LoanView>>> {
    Ok(Json(service.loans(&caller, Some(work), true).await?.into_iter().map(Into::into).collect()))
}

/// What whoever asks has to bring back.
#[utoipa::path(get, path = "/notenwart/api/v1/music/loans", tag = "loans",
    responses((status = 200, body = Vec<LoanView>), (status = 403, body = Problem)))]
pub(crate) async fn borrowed(State(service): State<Service>, Asked(caller): Asked) -> Answer<Json<Vec<LoanView>>> {
    Ok(Json(service.borrowed(&caller).await?.into_iter().map(Into::into).collect()))
}

/// Lends something of a work, for the roles admin and library. Someone with an account is reminded the day before it is
/// due, and once more when that day has passed.
#[utoipa::path(post, path = "/notenwart/api/v1/works/{work}/loans", tag = "loans", request_body = NewLoan,
    params(("work" = Uuid, Path, description = "the work")),
    responses((status = 201, body = LoanView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn lend(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(work): Path<Uuid>,
    body: Body<NewLoan>,
) -> Answer<(StatusCode, Json<LoanView>)> {
    let Json(new) = body?;
    Ok((StatusCode::CREATED, Json(service.lend(&caller, work, new.into()).await?.into())))
}

/// Writes a loan anew – returned, with the day –, for the roles admin and library.
#[utoipa::path(put, path = "/notenwart/api/v1/loans/{loan}", tag = "loans", request_body = NewLoan,
    params(("loan" = Uuid, Path, description = "the loan")),
    responses((status = 200, body = LoanView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn change_loan(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(loan): Path<Uuid>,
    body: Body<NewLoan>,
) -> Answer<Json<LoanView>> {
    let Json(new) = body?;
    Ok(Json(service.change_loan(&caller, loan, new.into()).await?.into()))
}

/// Deletes a loan from the list, for the roles admin and library.
#[utoipa::path(delete, path = "/notenwart/api/v1/loans/{loan}", tag = "loans",
    params(("loan" = Uuid, Path, description = "the loan")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn remove_loan(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(loan): Path<Uuid>,
) -> Answer<StatusCode> {
    service.remove_loan(&caller, loan).await?;
    Ok(StatusCode::NO_CONTENT)
}
