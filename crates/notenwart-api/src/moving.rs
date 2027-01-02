// SPDX-License-Identifier: AGPL-3.0-or-later
//! Taking a library from one place to another.

use std::io::{Error, ErrorKind, Write};

use axum::{
    Json, Router,
    body::{Body as Sent, Bytes},
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use futures_util::stream::unfold;
use notenwart_service::{Moved, Service};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::{Sender, channel};
use utoipa::{IntoParams, ToSchema};

use crate::{
    Body,
    answers::{Answer, to_the_end},
    asked::Asked,
    at,
    views::Problem,
    works::{encoded, whole},
};

/// How much is sent at once.
const PIECE: usize = 1 << 20;

pub(crate) fn transfers(largest_upload: usize) -> Router<Service> {
    let largest = || DefaultBodyLimit::max(largest_upload);
    Router::new()
        .route(&at("/library/import"), post(import_library).layer(largest()))
        .route(&at("/library/files/{sha256}"), put(add_library_file).layer(largest()))
}

/// On one device alone: on a server a library is its people's, too.
pub(crate) fn on_device() -> Router<Service> {
    Router::new().route(&at("/local/export"), get(export_library))
}

/// The library as a ZIP that is not encrypted, to be read in elsewhere or kept as a copy: `notenwart.json` and the files it
/// names.
#[utoipa::path(get, path = "/notenwart/api/v1/local/export", tag = "local",
    responses((status = 200, content_type = "application/octet-stream", body = Vec<u8>), (status = 401, body = Problem)))]
pub(crate) async fn export_library(State(service): State<Service>, Asked(caller): Asked) -> Answer<Response> {
    let out = service.take_out(&caller).await?;
    // Not said to be a ZIP, by name or type: Safari calls what has the type `.zip`, unpacks it and throws it away.
    let name = format!("{}.notenwart", out.name().replace(['/', '\\'], "-"));
    let (sender, receiver) = channel(4);
    tokio::task::spawn_blocking(move || {
        let failed = sender.clone();
        if let Err(error) = out.write(Pieces { sender, piece: Vec::with_capacity(PIECE) }) {
            // The answer has begun: it breaks off, and what came of it is no ZIP.
            tracing::error!(%error, "a library was not exported to its end");
            let _ = failed.blocking_send(Err(Error::other("the export failed")));
        }
    });
    let pieces = unfold(receiver, async |mut receiver| receiver.recv().await.map(|piece| (piece, receiver)));
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename*=UTF-8''{}", encoded(&name))),
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
    ];
    Ok((headers, Sent::from_stream(pieces)).into_response())
}

/// Sends what is written, piece by piece, no faster than it is read.
struct Pieces {
    sender: Sender<Result<Bytes, Error>>,
    piece: Vec<u8>,
}

impl Write for Pieces {
    fn write(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        self.piece.extend_from_slice(bytes);
        if self.piece.len() >= PIECE {
            self.flush()?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> Result<(), Error> {
        let piece = std::mem::replace(&mut self.piece, Vec::with_capacity(PIECE));
        if piece.is_empty() {
            return Ok(());
        }
        self.sender.blocking_send(Ok(piece.into())).map_err(|_| ErrorKind::BrokenPipe.into())
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct Trial {
    /// Whether to say only what would be done.
    #[serde(default)]
    trial: bool,
}

/// What reading a library in did, or would do.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct LibraryImport {
    /// Whether it was done: not on a trial.
    done: bool,
    works: usize,
    parts: usize,
    recordings: usize,
    ensembles: usize,
    programmes: usize,
    loans: usize,
    /// The files that are not here yet, by their SHA-256 in hexadecimal: they come first.
    missing: Vec<String>,
}

/// Reads a library in that was taken out elsewhere, for an admin of one without works and ensembles: the body is its
/// `notenwart.json`. Everything or nothing. Whoever asks becomes the person it was of; the instruments take the place of
/// those there. The same library is read in once at a server.
#[utoipa::path(post, path = "/notenwart/api/v1/library/import", tag = "library", params(Trial),
    request_body(content = Object, description = "`notenwart.json`, as it was in the ZIP"),
    responses((status = 200, body = LibraryImport), (status = 403, body = Problem), (status = 409, body = Problem),
        (status = 422, body = Problem)))]
pub(crate) async fn import_library(
    State(service): State<Service>,
    Asked(caller): Asked,
    Query(Trial { trial }): Query<Trial>,
    body: Body<Moved>,
) -> Answer<Json<LibraryImport>> {
    let Json(moved) = body?;
    let did = to_the_end(async move { service.take_in(&caller, moved, trial).await }).await?;
    Ok(Json(LibraryImport {
        done: did.done,
        works: did.works,
        parts: did.parts,
        recordings: did.recordings,
        ensembles: did.ensembles,
        programmes: did.programmes,
        loans: did.loans,
        missing: did.missing,
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct LibraryFile {
    /// Its `name` in `notenwart.json`.
    name: String,
    /// Its `part` there.
    #[serde(default)]
    part: bool,
}

/// Takes a file of a library before it is read in: the body is the file. Without the library it goes into the bin.
#[utoipa::path(put, path = "/notenwart/api/v1/library/files/{sha256}", tag = "library",
    params(("sha256" = String, Path, description = "the SHA-256 of the file in hexadecimal"), LibraryFile),
    request_body(content = Vec<u8>, content_type = "application/octet-stream",
        description = "at most `largest_upload` of the status"),
    responses((status = 204), (status = 403, body = Problem), (status = 409, body = Problem),
        (status = 413, body = Problem), (status = 422, body = Problem)))]
pub(crate) async fn add_library_file(
    State(service): State<Service>,
    Asked(caller): Asked,
    Path(sha256): Path<String>,
    Query(LibraryFile { name, part }): Query<LibraryFile>,
    request: Request,
) -> Answer<StatusCode> {
    service.may_take_in(&caller).await?;
    let bytes = whole(request, &service).await?.into();
    to_the_end(async move { service.take_file(&caller, &sha256, &name, part, bytes).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}
