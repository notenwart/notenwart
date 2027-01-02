// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who asks, for a handler: on a server whoever aktujo finds signed in; on one device its person, whom the program put into
//! the request once it knew it was them.

use axum::{extract::FromRequestParts, http::request::Parts};
use notenwart_service::Caller;

pub(crate) struct Asked(pub(crate) Caller);

impl<S: Send + Sync> FromRequestParts<S> for Asked {
    type Rejection = <aktujo_server::Caller as FromRequestParts<S>>::Rejection;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        if let Some(caller) = parts.extensions.get::<Caller>() {
            return Ok(Self(caller.clone()));
        }
        Ok(Self(aktujo_server::Caller::from_request_parts(parts, state).await?.into()))
    }
}
