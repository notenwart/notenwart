// SPDX-License-Identifier: AGPL-3.0-or-later
//! What kernoid and aktujo would tell anyone in the organisation, and a member of the library is not to know: who else is
//! in it. Pupils are often minors. aktujo lists the members of a space to each of them, and exports it with their names;
//! kernoid lists everyone who has a picture with their addresses.

use aktujo_server::Caller;
use axum::{
    Extension, Json, Router,
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{Method, StatusCode, Uri, header},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::get,
};
use notenwart_service::{Known, Service};
use serde_json::{Value, json};
use tower::ServiceExt;

const SPACES: &str = "/aktujo/api/v1/spaces/";
const PICTURES: &str = "/v1/avatars";
/// Asked by the gate alone, which reads what goes with the answer: only inside the server is known who asks.
const KNOWN: &str = "/notenwart/known";
/// The most bytes of the list of pictures; it has some 200 for each.
const LIST: usize = 16 * 1024 * 1024;

/// What the gate asks, for the server's routes.
pub(crate) fn routes(service: Service) -> Router {
    Router::new().route(KNOWN, get(known)).with_state(service)
}

async fn known(State(service): State<Service>, caller: Caller) -> Response {
    match service.may_know(&caller.into()).await {
        Ok(known) => (StatusCode::NOT_FOUND, Extension(known)).into_response(),
        Err(error) => failed(&error),
    }
}

/// `app`, with [`routes`] in it, behind the gate.
pub(crate) fn before(app: Router) -> Router {
    app.clone().layer(from_fn_with_state(Gate { app }, pass))
}

#[derive(Clone)]
struct Gate {
    app: Router,
}

async fn pass(State(gate): State<Gate>, request: Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    if let Some(rest) = path.strip_prefix(SPACES) {
        let (space, rest) = rest.split_once('/').unwrap_or((rest, ""));
        if *request.method() == Method::GET && rest.starts_with("documents/") {
            // aktujo decides which.
            return next.run(request).await;
        }
        return gate.space(space, request, next).await;
    }
    match path.strip_prefix(PICTURES) {
        Some("") => gate.pictures(request, next).await,
        Some(rest) if rest.starts_with('/') => gate.picture(&rest[1..], request, next).await,
        _ => next.run(request).await,
    }
}

impl Gate {
    /// In the space of the library a member reads the documents they are shown, and nothing else.
    async fn space(&self, space: &str, request: Request, next: Next) -> Response {
        let known = match self.known(asking(&request)).await {
            Ok(known) => known,
            Err(refused) => return refused,
        };
        if known.others || !known.is_library(space) {
            return next.run(request).await;
        }
        let why = "in the library, members see the documents they are shown and nothing else";
        (StatusCode::FORBIDDEN, Json(json!({ "error": why }))).into_response()
    }

    /// The list of pictures, down to one's own and those of whom notenwart shows; addresses go to the staff alone.
    async fn pictures(&self, mut request: Request, next: Next) -> Response {
        let known = match self.known(asking(&request)).await {
            Ok(known) => known,
            Err(refused) => return refused,
        };
        if known.every_picture() {
            return next.run(request).await;
        }
        // It is read here: as it is, not packed.
        request.headers_mut().remove(header::ACCEPT_ENCODING);
        let answer = next.run(request).await;
        if answer.status() != StatusCode::OK {
            return answer;
        }
        let Ok(list) = to_bytes(answer.into_body(), LIST).await else { return failed(&"the list of pictures") };
        let Ok(mut list) = serde_json::from_slice::<Vec<Value>>(&list) else { return failed(&"the list of pictures") };
        list.retain(|picture| picture["account"].as_str().is_some_and(|account| known.picture(account)));
        for picture in &mut list {
            if !known.addresses && picture["account"].as_str() != Some(&known.account) {
                picture["addresses"] = json!([]);
            }
        }
        Json(list).into_response()
    }

    async fn picture(&self, account: &str, request: Request, next: Next) -> Response {
        let known = match self.known(asking(&request)).await {
            Ok(known) => known,
            Err(refused) => return refused,
        };
        if known.picture(account) {
            return next.run(request).await;
        }
        // As if there were none.
        StatusCode::NOT_FOUND.into_response()
    }

    /// What whoever is asking may know; the error is the finished answer, for nobody gets past unknown.
    #[allow(clippy::result_large_err, reason = "the error is the finished answer, built once on the error path")]
    async fn known(&self, asking: Request) -> Result<Known, Response> {
        let answer = self.app.clone().oneshot(asking).await.unwrap_or_else(|never| match never {});
        answer.extensions().get::<Known>().cloned().ok_or(answer)
    }
}

/// The question to [`KNOWN`] of whoever sent `request`.
fn asking(request: &Request) -> Request {
    let mut asking = Request::new(Body::empty());
    *asking.uri_mut() = Uri::from_static(KNOWN);
    *asking.headers_mut() = request.headers().clone();
    // There is no body with this one.
    asking.headers_mut().remove(header::CONTENT_LENGTH);
    asking.headers_mut().remove(header::TRANSFER_ENCODING);
    *asking.extensions_mut() = request.extensions().clone();
    asking
}

fn failed(error: &dyn std::fmt::Display) -> Response {
    tracing::error!(%error, "whether someone may know the others is not known");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}
