// SPDX-License-Identifier: AGPL-3.0-or-later
//! Works, their PDFs and parts.

use axum::{
    Json, Router,
    body::{Body as RawBody, Bytes},
    extract::{DefaultBodyLimit, FromRequest, Path, Query, Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use notenwart_service::{File, Service, Size};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::{
    Body,
    answers::{Answer, Refused, to_the_end},
    asked::Asked,
    at,
    views::{
        NewPart, NewWork, PartView, PlayedPart, Problem, ProposalView, RecognitionView, SourceView, SuggestionsView,
        WorkDetail, WorkEntry, WorkView,
    },
};

pub(crate) fn quick() -> Router<Service> {
    Router::new()
        .route(&at("/works"), get(works).post(add_work))
        .route(&at("/works/suggestions"), get(suggestions))
        .route(&at("/works/{work}"), get(work).put(change_work).delete(remove_work))
        .route(&at("/sources/{source}"), axum::routing::delete(remove_source))
}

/// What reads, cuts, draws or sends whole PDFs.
pub(crate) fn transfers(largest_upload: usize) -> Router<Service> {
    let largest = || DefaultBodyLimit::max(largest_upload);
    Router::new()
        .route(&at("/recognition"), post(recognise).layer(largest()))
        .route(&at("/sources/{source}/recognition"), get(recognise_source))
        .route(&at("/sources/{source}/proposals"), get(proposals))
        .route(&at("/works/{work}/sources"), post(upload).layer(largest()))
        .route(&at("/works/{work}/parts"), post(add_part))
        .route(&at("/sources/{source}/file"), get(source_file))
        .route(&at("/sources/{source}/pages/{page}"), get(source_page))
        .route(&at("/parts/{part}"), get(part).patch(change_part).delete(remove_part))
        .route(&at("/parts/{part}/file"), get(part_file))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct Filter {
    /// Works with this in the title, a name, the instrumentation, a tag or the society's number, whatever its case.
    q: Option<String>,
    /// Works with exactly this tag.
    tag: Option<String>,
    /// How many at most; all of them if it is missing.
    limit: Option<u32>,
}

/// The works by title: for the roles admin and library all of them, for a leader those of the ensembles they lead.
#[utoipa::path(get, path = "/notenwart/api/v1/works", tag = "works", params(Filter),
    responses((status = 200, body = Vec<WorkEntry>), (status = 403, body = Problem)))]
pub(crate) async fn works(
    State(service): State<Service>,
    Asked(caller): Asked,
    Query(filter): Query<Filter>,
) -> Answer<Json<Vec<WorkEntry>>> {
    let filter = notenwart_service::Filter { text: filter.q, tag: filter.tag, limit: filter.limit };
    Ok(Json(service.works(&caller, filter).await?.into_iter().map(Into::into).collect()))
}

/// What was written about works before, the most used first: to suggest, and the tags to choose from.
#[utoipa::path(get, path = "/notenwart/api/v1/works/suggestions", tag = "works",
    responses((status = 200, body = SuggestionsView), (status = 403, body = Problem)))]
pub(crate) async fn suggestions(State(service): State<Service>, Asked(caller): Asked) -> Answer<Json<SuggestionsView>> {
    Ok(Json(service.suggestions(&caller).await?.into()))
}

/// Adds a work, for the roles admin and library.
#[utoipa::path(post, path = "/notenwart/api/v1/works", tag = "works", request_body = NewWork,
    responses((status = 201, body = WorkView), (status = 403, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn add_work(
    State(service): State<Service>,
    Asked(caller): Asked,
    body: Body<NewWork>,
) -> Answer<(StatusCode, Json<WorkView>)> {
    let Json(new) = body?;
    Ok((StatusCode::CREATED, Json(service.add_work(&caller, new.into()).await?.into())))
}

/// A work with its files and parts, for the roles admin and library and whoever leads an ensemble that plays it.
#[utoipa::path(get, path = "/notenwart/api/v1/works/{work}", tag = "works",
    params(("work" = Uuid, Path, description = "the work")),
    responses((status = 200, body = WorkDetail), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn work(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(work): Path<Uuid>,
) -> Answer<Json<WorkDetail>> {
    Ok(Json(service.work(&caller, work).await?.into()))
}

/// Writes all that is known about a work anew: what is missing is cleared. For the roles admin and library.
#[utoipa::path(put, path = "/notenwart/api/v1/works/{work}", tag = "works", request_body = NewWork,
    params(("work" = Uuid, Path, description = "the work")),
    responses((status = 200, body = WorkView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn change_work(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(work): Path<Uuid>,
    body: Body<NewWork>,
) -> Answer<Json<WorkView>> {
    let Json(new) = body?;
    Ok(Json(service.change_work(&caller, work, new.into()).await?.into()))
}

/// Deletes a work with its files and parts, for the roles admin and library.
#[utoipa::path(delete, path = "/notenwart/api/v1/works/{work}", tag = "works",
    params(("work" = Uuid, Path, description = "the work")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn remove_work(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(work): Path<Uuid>,
) -> Answer<StatusCode> {
    to_the_end(async move { service.remove_work(&caller, work).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct Upload {
    /// The name of the file.
    #[serde(default)]
    pub(crate) name: String,
}

/// Adds a PDF to a work, for the roles admin and library: the body is the file. The same file a second time is refused.
#[utoipa::path(post, path = "/notenwart/api/v1/works/{work}/sources", tag = "works",
    params(("work" = Uuid, Path, description = "the work"), Upload),
    request_body(content = Vec<u8>, content_type = "application/pdf", description = "at most `largest_upload` of the status"),
    responses((status = 201, body = SourceView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem), (status = 413, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn upload(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(work): Path<Uuid>,
    Query(file): Query<Upload>,
    request: Request,
) -> Answer<(StatusCode, Json<SourceView>)> {
    service.may_upload(&caller, work).await?;
    let bytes = whole(request, &service).await?;
    let source = to_the_end(async move { service.upload(&caller, work, &file.name, bytes.into()).await }).await?;
    Ok((StatusCode::CREATED, Json(source.into())))
}

/// The file that is the body of a request.
pub(crate) async fn whole(request: Request, service: &Service) -> Answer<Bytes> {
    Bytes::from_request(request, &()).await.map_err(|rejection| match rejection.status() {
        status @ StatusCode::PAYLOAD_TOO_LARGE => {
            let largest = service.largest_upload() / (1024 * 1024);
            Refused::new(status, "too_large", format!("the file is larger than {largest} MiB"))
        }
        status => Refused::new(status, "request", rejection.body_text()),
    })
}

/// Reads the first page of a PDF that is in no work yet, for the roles admin and library: the body is the file. What it
/// says is for a person to check; nothing is kept.
#[utoipa::path(post, path = "/notenwart/api/v1/recognition", tag = "works",
    request_body(content = Vec<u8>, content_type = "application/pdf", description = "at most `largest_upload` of the status"),
    responses((status = 200, body = RecognitionView), (status = 403, body = Problem), (status = 413, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn recognise(
    State(service): State<Service>,
    Asked(caller): Asked,
    request: Request,
) -> Answer<Json<RecognitionView>> {
    service.may_recognise(&caller).await?;
    let bytes = whole(request, &service).await?;
    Ok(Json(service.recognise(&caller, bytes.into()).await?.into()))
}

/// Reads the first page of an uploaded file, for the roles admin and library.
#[utoipa::path(get, path = "/notenwart/api/v1/sources/{source}/recognition", tag = "works",
    params(("source" = Uuid, Path, description = "the file")),
    responses((status = 200, body = RecognitionView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn recognise_source(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(source): Path<Uuid>,
) -> Answer<Json<RecognitionView>> {
    Ok(Json(service.recognise_source(&caller, source).await?.into()))
}

/// The parts in a file with several, by what is at the top of its pages, for the roles admin and library: to check and then
/// cut. While the file is still being read – scans take seconds a page – the answer is 409 `not_read`.
#[utoipa::path(get, path = "/notenwart/api/v1/sources/{source}/proposals", tag = "works",
    params(("source" = Uuid, Path, description = "the file")),
    responses((status = 200, body = Vec<ProposalView>), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem)))]
pub(crate) async fn proposals(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(source): Path<Uuid>,
) -> Answer<Json<Vec<ProposalView>>> {
    Ok(Json(service.proposals(&caller, source).await?.into_iter().map(Into::into).collect()))
}

/// Deletes a file with the parts cut from it, for the roles admin and library.
#[utoipa::path(delete, path = "/notenwart/api/v1/sources/{source}", tag = "works",
    params(("source" = Uuid, Path, description = "the file")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn remove_source(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(source): Path<Uuid>,
) -> Answer<StatusCode> {
    to_the_end(async move { service.remove_source(&caller, source).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A PDF as it was uploaded, for the roles admin and library.
#[utoipa::path(get, path = "/notenwart/api/v1/sources/{source}/file", tag = "works",
    params(("source" = Uuid, Path, description = "the file"), Download),
    responses((status = 200, content_type = "application/pdf", body = Vec<u8>), (status = 403, body = Problem),
        (status = 404, body = Problem)))]
pub(crate) async fn source_file(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(source): Path<Uuid>,
    Query(download): Query<Download>,
) -> Answer<Response> {
    Ok(pdf(service.source_file(&caller, source).await?, download))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct Drawing {
    /// Large enough to read; otherwise small, to tell pages apart.
    #[serde(default)]
    large: bool,
}

/// A picture of a page of an uploaded PDF, for the roles admin and library.
#[utoipa::path(get, path = "/notenwart/api/v1/sources/{source}/pages/{page}", tag = "works",
    params(("source" = Uuid, Path, description = "the file"), ("page" = u32, Path, description = "from 1"), Drawing),
    responses((status = 200, content_type = "image/png", body = Vec<u8>), (status = 403, body = Problem),
        (status = 404, body = Problem)))]
pub(crate) async fn source_page(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path((source, page)): Path<(Uuid, u32)>,
    Query(drawing): Query<Drawing>,
) -> Answer<Response> {
    let size = if drawing.large { Size::Large } else { Size::Small };
    let picture = service.source_page(&caller, source, page, size).await?;
    let headers = [
        (header::CONTENT_TYPE, picture.media_type),
        // A file never changes.
        (header::CACHE_CONTROL, "private, max-age=31536000, immutable"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    Ok((headers, picture.bytes).into_response())
}

/// Cuts a part from a file of the work, for the roles admin and library.
#[utoipa::path(post, path = "/notenwart/api/v1/works/{work}/parts", tag = "works", request_body = NewPart,
    params(("work" = Uuid, Path, description = "the work")),
    responses((status = 201, body = PartView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn add_part(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(work): Path<Uuid>,
    body: Body<NewPart>,
) -> Answer<(StatusCode, Json<PartView>)> {
    let Json(new) = body?;
    let part = to_the_end(async move { service.add_part(&caller, work, new.into()).await }).await?;
    Ok((StatusCode::CREATED, Json(part.into())))
}

/// A part to play from, for whoever sees it.
#[utoipa::path(get, path = "/notenwart/api/v1/parts/{part}", tag = "works",
    params(("part" = Uuid, Path, description = "the part")),
    responses((status = 200, body = PlayedPart), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn part(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(part): Path<Uuid>,
) -> Answer<Json<PlayedPart>> {
    let (part, work) = service.part(&caller, part).await?;
    Ok(Json(PlayedPart::new(part, work)))
}

/// Writes a part anew, for the roles admin and library; its PDF is made again if it has other pages.
#[utoipa::path(patch, path = "/notenwart/api/v1/parts/{part}", tag = "works", request_body = NewPart,
    params(("part" = Uuid, Path, description = "the part")),
    responses((status = 200, body = PartView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn change_part(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(part): Path<Uuid>,
    body: Body<NewPart>,
) -> Answer<Json<PartView>> {
    let Json(new) = body?;
    Ok(Json(to_the_end(async move { service.change_part(&caller, part, new.into()).await }).await?.into()))
}

/// Deletes a part, for the roles admin and library.
#[utoipa::path(delete, path = "/notenwart/api/v1/parts/{part}", tag = "works",
    params(("part" = Uuid, Path, description = "the part")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn remove_part(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(part): Path<Uuid>,
) -> Answer<StatusCode> {
    to_the_end(async move { service.remove_part(&caller, part).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The PDF of a part, for the roles admin and library.
#[utoipa::path(get, path = "/notenwart/api/v1/parts/{part}/file", tag = "works",
    params(("part" = Uuid, Path, description = "the part"), Download),
    responses((status = 200, content_type = "application/pdf", body = Vec<u8>), (status = 403, body = Problem),
        (status = 404, body = Problem)))]
pub(crate) async fn part_file(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(part): Path<Uuid>,
    Query(download): Query<Download>,
) -> Answer<Response> {
    Ok(pdf(service.part_file(&caller, part).await?, download))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct Download {
    /// To save it, not to show it.
    #[serde(default)]
    download: bool,
}

impl Download {
    /// How the browser is told to treat it.
    pub(crate) fn shown(&self) -> &'static str {
        if self.download { "attachment" } else { "inline" }
    }
}

pub(crate) fn pdf(file: File, download: Download) -> Response {
    let shown = download.shown();
    let headers = [
        (header::CONTENT_TYPE, "application/pdf".to_owned()),
        (header::CONTENT_DISPOSITION, format!("{shown}; filename*=UTF-8''{}", encoded(&file.name))),
        (header::CACHE_CONTROL, "private, no-cache".to_owned()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
    ];
    (headers, RawBody::from(file.bytes)).into_response()
}

/// The name of a file as RFC 5987 writes it.
pub(crate) fn encoded(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_of_files_in_a_header() {
        assert_eq!(super::encoded("Märsche – 1.pdf"), "M%C3%A4rsche%20%E2%80%93%201.pdf");
    }
}
