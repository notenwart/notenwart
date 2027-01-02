// SPDX-License-Identifier: AGPL-3.0-or-later
//! Instruments with their families, and ensembles.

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
    answers::{Answer, to_the_end},
    asked::Asked,
    at,
    views::{
        CandidateView, EnsembleDetail, EnsembleView, FamilyView, GivenWorks, GrantView, InstrumentView, MemberView,
        Merge, MyEnsemble, NewEnsemble, NewFamily, NewInstrument, NewMember, Problem,
    },
};

pub(crate) fn quick() -> Router<Service> {
    Router::new()
        .route(&at("/instruments"), get(instruments).post(add_instrument))
        .route(&at("/instruments/{instrument}"), put(change_instrument).delete(remove_instrument))
        .route(&at("/instruments/{instrument}/merge"), post(merge_instrument))
        .route(&at("/instrument-families"), get(families).post(add_family))
        .route(&at("/instrument-families/{family}"), put(change_family).delete(remove_family))
        .route(&at("/music"), get(music))
        .route(&at("/ensembles"), get(ensembles).post(add_ensemble))
        .route(&at("/ensembles/{ensemble}"), get(ensemble).put(change_ensemble).delete(remove_ensemble))
        .route(&at("/ensembles/{ensemble}/candidates"), get(candidates))
        .route(&at("/ensembles/{ensemble}/members/{account}"), put(put_member).delete(remove_member))
        .route(&at("/ensembles/{ensemble}/works"), post(give_works))
        .route(&at("/ensembles/{ensemble}/works/{work}"), axum::routing::delete(take_work))
        .route(&at("/ensembles/{ensemble}/grants"), get(grants))
        .route(&at("/ensembles/{ensemble}/grants/{account}/{part}"), put(grant).delete(take_back))
}

/// The instruments of the library, in its order.
#[utoipa::path(get, path = "/notenwart/api/v1/instruments", tag = "instruments",
    responses((status = 200, body = Vec<InstrumentView>), (status = 403, body = Problem)))]
pub(crate) async fn instruments(
    State(service): State<Service>,
    Asked(caller): Asked,
) -> Answer<Json<Vec<InstrumentView>>> {
    Ok(Json(service.instruments(&caller).await?.into_iter().map(Into::into).collect()))
}

/// Adds an instrument, for the roles admin and library.
#[utoipa::path(post, path = "/notenwart/api/v1/instruments", tag = "instruments", request_body = NewInstrument,
    responses((status = 201, body = InstrumentView), (status = 403, body = Problem), (status = 409, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn add_instrument(
    State(service): State<Service>,
    Asked(caller): Asked,
    body: Body<NewInstrument>,
) -> Answer<(StatusCode, Json<InstrumentView>)> {
    let Json(new) = body?;
    Ok((StatusCode::CREATED, Json(service.add_instrument(&caller, new.into()).await?.into())))
}

/// Writes an instrument anew, for the roles admin and library.
#[utoipa::path(put, path = "/notenwart/api/v1/instruments/{instrument}", tag = "instruments",
    request_body = NewInstrument, params(("instrument" = Uuid, Path, description = "the instrument")),
    responses((status = 200, body = InstrumentView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn change_instrument(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(instrument): Path<Uuid>,
    body: Body<NewInstrument>,
) -> Answer<Json<InstrumentView>> {
    let Json(new) = body?;
    Ok(Json(service.change_instrument(&caller, instrument, new.into()).await?.into()))
}

/// Deletes an instrument that nothing uses, for the roles admin and library.
#[utoipa::path(delete, path = "/notenwart/api/v1/instruments/{instrument}", tag = "instruments",
    params(("instrument" = Uuid, Path, description = "the instrument")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem)))]
pub(crate) async fn remove_instrument(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(instrument): Path<Uuid>,
) -> Answer<StatusCode> {
    service.remove_instrument(&caller, instrument).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Folds an instrument into another, for the roles admin and library: parts and members that had it have the other one,
/// which is found by its names from then on. The one that stays.
#[utoipa::path(post, path = "/notenwart/api/v1/instruments/{instrument}/merge", tag = "instruments",
    request_body = Merge, params(("instrument" = Uuid, Path, description = "the instrument that goes")),
    responses((status = 200, body = InstrumentView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn merge_instrument(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(instrument): Path<Uuid>,
    body: Body<Merge>,
) -> Answer<Json<InstrumentView>> {
    let Json(merge) = body?;
    Ok(Json(service.merge_instrument(&caller, instrument, merge.into).await?.into()))
}

/// The families of the instruments, in the library's order.
#[utoipa::path(get, path = "/notenwart/api/v1/instrument-families", tag = "instruments",
    responses((status = 200, body = Vec<FamilyView>), (status = 403, body = Problem)))]
pub(crate) async fn families(State(service): State<Service>, Asked(caller): Asked) -> Answer<Json<Vec<FamilyView>>> {
    Ok(Json(service.families(&caller).await?.into_iter().map(Into::into).collect()))
}

/// Adds a family, for the roles admin and library.
#[utoipa::path(post, path = "/notenwart/api/v1/instrument-families", tag = "instruments", request_body = NewFamily,
    responses((status = 201, body = FamilyView), (status = 403, body = Problem), (status = 409, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn add_family(
    State(service): State<Service>,
    Asked(caller): Asked,
    body: Body<NewFamily>,
) -> Answer<(StatusCode, Json<FamilyView>)> {
    let Json(new) = body?;
    Ok((StatusCode::CREATED, Json(service.add_family(&caller, &new.name, new.sort).await?.into())))
}

/// Writes a family anew, for the roles admin and library.
#[utoipa::path(put, path = "/notenwart/api/v1/instrument-families/{family}", tag = "instruments",
    request_body = NewFamily, params(("family" = Uuid, Path, description = "the family")),
    responses((status = 200, body = FamilyView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn change_family(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(family): Path<Uuid>,
    body: Body<NewFamily>,
) -> Answer<Json<FamilyView>> {
    let Json(new) = body?;
    Ok(Json(service.change_family(&caller, family, &new.name, new.sort).await?.into()))
}

/// Deletes a family without instruments, for the roles admin and library.
#[utoipa::path(delete, path = "/notenwart/api/v1/instrument-families/{family}", tag = "instruments",
    params(("family" = Uuid, Path, description = "the family")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem)))]
pub(crate) async fn remove_family(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(family): Path<Uuid>,
) -> Answer<StatusCode> {
    service.remove_family(&caller, family).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The ensembles by name: for the roles admin and library all of them, for everybody else their own.
#[utoipa::path(get, path = "/notenwart/api/v1/ensembles", tag = "ensembles",
    responses((status = 200, body = Vec<EnsembleView>), (status = 403, body = Problem)))]
pub(crate) async fn ensembles(State(service): State<Service>, Asked(caller): Asked) -> Answer<Json<Vec<EnsembleView>>> {
    Ok(Json(service.ensembles(&caller).await?.into_iter().map(Into::into).collect()))
}

/// Adds an ensemble, for the roles admin and library.
#[utoipa::path(post, path = "/notenwart/api/v1/ensembles", tag = "ensembles", request_body = NewEnsemble,
    responses((status = 201, body = EnsembleView), (status = 403, body = Problem), (status = 409, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn add_ensemble(
    State(service): State<Service>,
    Asked(caller): Asked,
    body: Body<NewEnsemble>,
) -> Answer<(StatusCode, Json<EnsembleView>)> {
    let Json(new) = body?;
    Ok((StatusCode::CREATED, Json(service.add_ensemble(&caller, &new.name, new.description).await?.into())))
}

/// An ensemble with its members and works, for those in it and the roles admin and library. Whoever does not look after
/// it sees no member but themselves.
#[utoipa::path(get, path = "/notenwart/api/v1/ensembles/{ensemble}", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 200, body = EnsembleDetail), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn ensemble(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
) -> Answer<Json<EnsembleDetail>> {
    Ok(Json(service.ensemble(&caller, ensemble).await?.into()))
}

/// Writes name and description anew, for the roles admin and library and whoever leads it.
#[utoipa::path(put, path = "/notenwart/api/v1/ensembles/{ensemble}", tag = "ensembles", request_body = NewEnsemble,
    params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 200, body = EnsembleView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn change_ensemble(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
    body: Body<NewEnsemble>,
) -> Answer<Json<EnsembleView>> {
    let Json(new) = body?;
    Ok(Json(service.change_ensemble(&caller, ensemble, &new.name, new.description).await?.into()))
}

/// Deletes an ensemble, for the roles admin and library. People and works stay in the library.
#[utoipa::path(delete, path = "/notenwart/api/v1/ensembles/{ensemble}", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn remove_ensemble(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
) -> Answer<StatusCode> {
    service.remove_ensemble(&caller, ensemble).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The people of the library who are not in the ensemble, by name, for the roles admin and library and whoever leads it.
#[utoipa::path(get, path = "/notenwart/api/v1/ensembles/{ensemble}/candidates", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 200, body = Vec<CandidateView>), (status = 403, body = Problem),
        (status = 404, body = Problem)))]
pub(crate) async fn candidates(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
) -> Answer<Json<Vec<CandidateView>>> {
    Ok(Json(service.candidates(&caller, ensemble).await?.into_iter().map(Into::into).collect()))
}

/// Puts someone of the library into an ensemble, or changes what they play there. For the roles admin and library and
/// whoever leads it; only the former say who leads.
#[utoipa::path(put, path = "/notenwart/api/v1/ensembles/{ensemble}/members/{account}", tag = "ensembles",
    request_body = NewMember,
    params(("ensemble" = Uuid, Path, description = "the ensemble"),
        ("account" = Uuid, Path, description = "their account")),
    responses((status = 200, body = MemberView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn put_member(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path((ensemble, account)): Path<(Uuid, Uuid)>,
    body: Body<NewMember>,
) -> Answer<Json<MemberView>> {
    let Json(new) = body?;
    let plays = new.plays.into_iter().map(Into::into).collect();
    let put = async move { service.put_member(&caller, ensemble, account, new.leads, plays).await };
    Ok(Json(to_the_end(put).await?.into()))
}

/// Takes someone out of an ensemble, for the roles admin and library and whoever leads it; a leader only for the former.
#[utoipa::path(delete, path = "/notenwart/api/v1/ensembles/{ensemble}/members/{account}", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble"),
        ("account" = Uuid, Path, description = "their account")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn remove_member(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path((ensemble, account)): Path<(Uuid, Uuid)>,
) -> Answer<StatusCode> {
    service.remove_member(&caller, ensemble, account).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Gives works to an ensemble, all or none, for the roles admin and library, and for whoever leads it works of the
/// ensembles they lead.
#[utoipa::path(post, path = "/notenwart/api/v1/ensembles/{ensemble}/works", tag = "ensembles",
    request_body = GivenWorks, params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn give_works(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
    body: Body<GivenWorks>,
) -> Answer<StatusCode> {
    let Json(given) = body?;
    service.give_works(&caller, ensemble, &given.works).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Takes a work from an ensemble; it stays in the library.
#[utoipa::path(delete, path = "/notenwart/api/v1/ensembles/{ensemble}/works/{work}", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble"), ("work" = Uuid, Path, description = "the work")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn take_work(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path((ensemble, work)): Path<(Uuid, Uuid)>,
) -> Answer<StatusCode> {
    service.take_work(&caller, ensemble, work).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The music of whoever asks: their ensembles by name, with the works and parts they see there.
#[utoipa::path(get, path = "/notenwart/api/v1/music", tag = "ensembles",
    responses((status = 200, body = Vec<MyEnsemble>), (status = 403, body = Problem)))]
pub(crate) async fn music(State(service): State<Service>, Asked(caller): Asked) -> Answer<Json<Vec<MyEnsemble>>> {
    Ok(Json(service.music(&caller).await?.into_iter().map(Into::into).collect()))
}

/// The single parts granted to members of an ensemble, for the roles admin and library and whoever leads it.
#[utoipa::path(get, path = "/notenwart/api/v1/ensembles/{ensemble}/grants", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble")),
    responses((status = 200, body = Vec<GrantView>), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn grants(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(ensemble): Path<Uuid>,
) -> Answer<Json<Vec<GrantView>>> {
    Ok(Json(service.grants(&caller, ensemble).await?.into_iter().map(Into::into).collect()))
}

/// Grants one more part of a work the ensemble plays to a member, for as long as both stay in it. For the roles admin and
/// library and whoever leads it.
#[utoipa::path(put, path = "/notenwart/api/v1/ensembles/{ensemble}/grants/{account}/{part}", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble"),
        ("account" = Uuid, Path, description = "their account"), ("part" = Uuid, Path, description = "the part")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn grant(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path((ensemble, account, part)): Path<(Uuid, Uuid, Uuid)>,
) -> Answer<StatusCode> {
    service.grant(&caller, ensemble, account, part).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Takes a single part back.
#[utoipa::path(delete, path = "/notenwart/api/v1/ensembles/{ensemble}/grants/{account}/{part}", tag = "ensembles",
    params(("ensemble" = Uuid, Path, description = "the ensemble"),
        ("account" = Uuid, Path, description = "their account"), ("part" = Uuid, Path, description = "the part")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn take_back(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path((ensemble, account, part)): Path<(Uuid, Uuid, Uuid)>,
) -> Answer<StatusCode> {
    service.take_back(&caller, ensemble, account, part).await?;
    Ok(StatusCode::NO_CONTENT)
}
