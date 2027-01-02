// SPDX-License-Identifier: AGPL-3.0-or-later
//! Recordings of works.

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch},
};
use notenwart_service::{Service, core::recordings::Wanted};
use uuid::Uuid;

use crate::{
    Body,
    answers::{Answer, to_the_end},
    asked::Asked,
    at,
    views::{AboutRecording, Problem, RecordingView},
    works::{Download, Upload, encoded, whole},
};

pub(crate) fn transfers(largest_upload: usize) -> Router<Service> {
    let largest = DefaultBodyLimit::max(largest_upload);
    Router::new()
        .route(&at("/works/{work}/recordings"), get(recordings).post(add_recording).layer(largest))
        .route(&at("/recordings/{recording}"), patch(change_recording).delete(remove_recording))
        .route(&at("/recordings/{recording}/file"), get(recording_file))
}

/// The recordings of a work, for whoever sees a part of it.
#[utoipa::path(get, path = "/notenwart/api/v1/works/{work}/recordings", tag = "recordings",
    params(("work" = Uuid, Path, description = "the work")),
    responses((status = 200, body = Vec<RecordingView>), (status = 403, body = Problem),
        (status = 404, body = Problem)))]
pub(crate) async fn recordings(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(work): Path<Uuid>,
) -> Answer<Json<Vec<RecordingView>>> {
    Ok(Json(service.recordings(&caller, work).await?.into_iter().map(Into::into).collect()))
}

/// Adds a recording, for the roles admin and library and whoever leads an ensemble that plays the work: the body is the
/// file. The same file a second time is refused.
#[utoipa::path(post, path = "/notenwart/api/v1/works/{work}/recordings", tag = "recordings",
    params(("work" = Uuid, Path, description = "the work"), Upload, AboutRecording),
    request_body(content = Vec<u8>, content_type = "audio/*", description = "at most `largest_upload` of the status"),
    responses((status = 201, body = RecordingView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 409, body = Problem), (status = 413, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn add_recording(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(work): Path<Uuid>,
    Query(Upload { name }): Query<Upload>,
    Query(about): Query<AboutRecording>,
    request: Request,
) -> Answer<(StatusCode, Json<RecordingView>)> {
    service.may_record(&caller, work).await?;
    let bytes = whole(request, &service).await?.into();
    let adding = async move { service.add_recording(&caller, work, &name, about.into(), bytes).await };
    Ok((StatusCode::CREATED, Json(to_the_end(adding).await?.into())))
}

/// Writes all that is known about a recording anew, for whoever may add one.
#[utoipa::path(patch, path = "/notenwart/api/v1/recordings/{recording}", tag = "recordings",
    request_body = AboutRecording, params(("recording" = Uuid, Path, description = "the recording")),
    responses((status = 200, body = RecordingView), (status = 403, body = Problem), (status = 404, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn change_recording(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(recording): Path<Uuid>,
    body: Body<AboutRecording>,
) -> Answer<Json<RecordingView>> {
    let Json(about) = body?;
    Ok(Json(service.change_recording(&caller, recording, about.into()).await?.into()))
}

/// Deletes a recording, for whoever may add one.
#[utoipa::path(delete, path = "/notenwart/api/v1/recordings/{recording}", tag = "recordings",
    params(("recording" = Uuid, Path, description = "the recording")),
    responses((status = 204), (status = 403, body = Problem), (status = 404, body = Problem)))]
pub(crate) async fn remove_recording(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(recording): Path<Uuid>,
) -> Answer<StatusCode> {
    to_the_end(async move { service.remove_recording(&caller, recording).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The file of a recording, for whoever sees a part of its work; with `Range`, some of its bytes.
#[utoipa::path(get, path = "/notenwart/api/v1/recordings/{recording}/file", tag = "recordings",
    params(("recording" = Uuid, Path, description = "the recording"), Download),
    responses((status = 200, content_type = "audio/*", body = Vec<u8>),
        (status = 206, content_type = "audio/*", body = Vec<u8>), (status = 403, body = Problem),
        (status = 404, body = Problem), (status = 409, body = Problem), (status = 416, body = Problem)))]
pub(crate) async fn recording_file(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(recording): Path<Uuid>,
    Query(download): Query<Download>,
    headers: HeaderMap,
) -> Answer<Response> {
    // `If-Range` needs no look: the file of a recording never changes.
    let wanted = headers.get(header::RANGE).and_then(|range| range.to_str().ok()).and_then(Wanted::read);
    let heard = service.recording_file(&caller, recording, wanted).await?;
    let mut headers = vec![
        (header::CONTENT_TYPE, heard.media_type),
        (header::ACCEPT_RANGES, "bytes".to_owned()),
        (header::CONTENT_DISPOSITION, format!("{}; filename*=UTF-8''{}", download.shown(), encoded(&heard.name))),
        (header::CACHE_CONTROL, "private, no-cache".to_owned()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
    ];
    let status = heard.range.map_or(StatusCode::OK, |range| {
        let said = format!("bytes {}-{}/{}", range.start, range.end - 1, heard.size);
        headers.push((header::CONTENT_RANGE, said));
        StatusCode::PARTIAL_CONTENT
    });
    Ok((status, axum::response::AppendHeaders(headers), heard.bytes).into_response())
}
