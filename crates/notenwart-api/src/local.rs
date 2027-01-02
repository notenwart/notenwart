// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who may ask on one device (`notenwart local`). There are no accounts, but other programs and every web page that is
//! open there reach the same address: without a session nothing is answered but the empty web app. A session is given for
//! the secret the app started the program with, or for a code that works once and not for long, which comes with a link. All
//! of it is in memory and ends with the program.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::post,
};
use kernoid_crypt::secret::{NoRandomness, eq, lookup_hash, token};
use notenwart_service::Caller;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    Body,
    answers::{Answer, Refused},
    at,
    views::Problem,
};

/// How long a session lasts, if the program runs that long.
const SESSION: Duration = Duration::from_hours(30 * 24);
/// How long a link opens the web app: long enough for a browser to start.
const LINK: Duration = Duration::from_mins(1);
/// The most sessions at once; the oldest goes for a new one.
const MOST: usize = 100;
const COOKIE: &str = "notenwart_local";

/// The sessions of one run of the program, for its one person.
#[derive(Clone)]
pub struct Access(Arc<Inner>);

struct Inner {
    caller: Caller,
    /// What the app started the program with.
    secret: Option<String>,
    held: Mutex<Held>,
}

/// Each by the hash of its token or code, with when it ends.
#[derive(Default)]
struct Held {
    sessions: HashMap<[u8; 32], Instant>,
    codes: HashMap<[u8; 32], Instant>,
}

impl std::fmt::Debug for Access {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Access(…)")
    }
}

impl Access {
    /// For `caller`, who gets a session for `secret`, if there is one.
    pub fn new(caller: Caller, secret: Option<String>) -> Self {
        Self(Arc::new(Inner { caller, secret, held: Mutex::default() }))
    }

    /// The path of the web app with a code in it that opens it once, within a minute. It is in the fragment, which a browser
    /// sends nowhere.
    pub fn link(&self) -> Result<String, NoRandomness> {
        self.link_for(LINK)
    }

    /// As [`link`](Self::link), for as long as `lasts`: for someone who has to copy it.
    pub fn link_for(&self, lasts: Duration) -> Result<String, NoRandomness> {
        let code = token()?;
        self.held().codes.insert(lookup_hash(&code), Instant::now() + lasts);
        Ok(format!("/notenwart/#open={code}"))
    }

    /// `app`, whose API answers nobody without a session.
    pub fn before(&self, app: Router) -> Router {
        let access = self.clone();
        let own = Router::new()
            .route(&at("/local/session"), post(session))
            .route(&at("/local/open"), post(open))
            .route(&at("/local/browser"), post(browser))
            .with_state(access.clone());
        own.merge(app.layer(from_fn_with_state(access, pass)))
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        let mut held = self.0.held.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        held.sessions.retain(|_, ends| *ends > now);
        held.codes.retain(|_, ends| *ends > now);
        held
    }

    fn begin(&self) -> Answer<String> {
        let token = token().map_err(|error| {
            tracing::error!(%error, "no session");
            Refused::new(StatusCode::INTERNAL_SERVER_ERROR, "server", error.to_string())
        })?;
        let mut held = self.held();
        if held.sessions.len() >= MOST
            && let Some(oldest) = held.sessions.iter().min_by_key(|(_, ends)| **ends).map(|(hash, _)| *hash)
        {
            held.sessions.remove(&oldest);
        }
        held.sessions.insert(lookup_hash(&token), Instant::now() + SESSION);
        Ok(token)
    }

    /// Whether a request is in a session: the app sends it with each, the browser has a cookie, as what an `<img>` or an
    /// `<audio>` loads carries nothing else.
    fn is_open(&self, headers: &HeaderMap) -> bool {
        let text = |value: &header::HeaderValue| value.to_str().unwrap_or_default().to_owned();
        let bearer = headers.get(header::AUTHORIZATION).map(text);
        let bearer = bearer.as_deref().and_then(|value| value.strip_prefix("Bearer ")).map(str::to_owned);
        let cookies = headers.get_all(header::COOKIE).iter().map(text).collect::<Vec<_>>().join(";");
        let cookie = cookies.split(';').filter_map(|cookie| cookie.trim().split_once('='));
        let cookie = cookie.filter(|(name, _)| *name == COOKIE).map(|(_, value)| value.to_owned());
        let held = self.held();
        bearer.into_iter().chain(cookie).any(|token| held.sessions.contains_key(&lookup_hash(token)))
    }
}

/// Lets a request through as the person's own if it is in a session. What is no API is the web app's files, which say
/// nothing about anyone.
async fn pass(State(access): State<Access>, mut request: Request, next: Next) -> Response {
    if !request.uri().path().starts_with(crate::PATH) {
        return next.run(request).await;
    }
    if !access.is_open(request.headers()) {
        return closed().into_response();
    }
    request.extensions_mut().insert(access.0.caller.clone());
    next.run(request).await
}

fn closed() -> Refused {
    let said = "notenwart on this device opens with a link of its own: from its app or from where it was started";
    Refused::new(StatusCode::UNAUTHORIZED, "local_closed", said.into())
}

#[derive(Deserialize, ToSchema)]
pub(crate) struct Secret {
    /// What the app started the program with.
    secret: String,
}

#[derive(Deserialize, ToSchema)]
pub(crate) struct Code {
    /// From the fragment of the link.
    code: String,
}

/// A session of the app, as kernoid's API tells one.
#[derive(Serialize, ToSchema)]
pub(crate) struct SessionView {
    /// To be sent as `Authorization: Bearer …`.
    token: String,
    expires_at: String,
    account: SessionAccount,
}

#[derive(Serialize, ToSchema)]
struct SessionAccount {
    id: String,
    address: String,
    display_name: String,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct LinkView {
    /// Where the web app opens, once and within a minute: to be put after the address of the program.
    path: String,
}

/// On one device alone: a session for the app that started the program, for the secret it gave it. As often as it asks.
#[utoipa::path(post, path = "/notenwart/api/v1/local/session", tag = "local", request_body = Secret,
    responses((status = 200, body = SessionView), (status = 401, body = Problem)))]
pub(crate) async fn session(State(access): State<Access>, body: Body<Secret>) -> Answer<Json<SessionView>> {
    let Json(Secret { secret }) = body?;
    if !access.0.secret.as_ref().is_some_and(|own| eq(own.as_bytes(), secret.as_bytes())) {
        return Err(closed());
    }
    let account = &access.0.caller.account;
    Ok(Json(SessionView {
        token: access.begin()?,
        expires_at: (jiff::Timestamp::now() + SESSION).to_string(),
        account: SessionAccount {
            id: account.id.clone(),
            address: account.address.clone(),
            display_name: account.name.clone(),
        },
    }))
}

/// On one device alone: a link that opens the web app in the browser, signed in.
#[utoipa::path(post, path = "/notenwart/api/v1/local/browser", tag = "local",
    responses((status = 200, body = LinkView), (status = 401, body = Problem)))]
pub(crate) async fn browser(State(access): State<Access>, headers: HeaderMap) -> Answer<Json<LinkView>> {
    if !access.is_open(&headers) {
        return Err(closed());
    }
    let path = access.link().map_err(|error| {
        tracing::error!(%error, "no link");
        Refused::new(StatusCode::INTERNAL_SERVER_ERROR, "server", error.to_string())
    })?;
    Ok(Json(LinkView { path }))
}

/// On one device alone: opens the web app in this browser for the code of a link. The session is in a cookie.
#[utoipa::path(post, path = "/notenwart/api/v1/local/open", tag = "local", request_body = Code,
    responses((status = 204), (status = 401, body = Problem)))]
pub(crate) async fn open(State(access): State<Access>, body: Body<Code>) -> Answer<Response> {
    let Json(Code { code }) = body?;
    // Taken out, whatever comes of it: it works once.
    if access.held().codes.remove(&lookup_hash(&code)).is_none() {
        return Err(closed());
    }
    let cookie = format!("{COOKIE}={}; Path=/notenwart/; HttpOnly; SameSite=Strict", access.begin()?);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}
