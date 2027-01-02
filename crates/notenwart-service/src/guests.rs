// SPDX-License-Identifier: AGPL-3.0-or-later
//! Links for people without an account. Whoever looks after an ensemble makes them; whoever has one sees the parts it
//! names, and nothing else, until its last day. A guest is nobody in the space: the server reads the file for them.

use std::net::IpAddr;

use aktujo_service::{Acting, DocumentId, Sha256Hash, SpaceId, fetching};
use jiff::SignedDuration;
use kernoid_accounts::IdentityError;
use kernoid_platform::limits::{Consequence, Count, Fails, Meter, address_scope};
use notenwart_core::guests::Details;
use notenwart_store::guests::{self, Link, Open, Shown};
use uuid::Uuid;

use crate::{
    Caller, Error, File, Refusal, Result, Service, parsed, uuid,
    works::{not_ready, part_name},
};

/// Links that are none, by address: nobody guesses one, but nobody shall try without end either.
const WRONG: Meter = Meter { name: "notenwart.guest_links", window: 15 * 60, fails: Fails::Closed };
/// How many of them stop an address, the first time for a quarter of an hour, then twice as long each time.
const TRIES: u64 = 20;
const STOP: Consequence =
    Consequence { meter: WRONG.name, first: SignedDuration::from_mins(15), most: SignedDuration::from_hours(24) };

/// A new link: only now it can be seen.
#[derive(Debug, Clone)]
pub struct NewLink {
    pub url: String,
    pub expires_on: String,
}

/// What a guest sees.
#[derive(Debug, Clone)]
pub struct GuestView {
    pub link: Open,
    pub parts: Vec<Shown>,
}

impl Service {
    pub async fn guest_links(&self, caller: &Caller, ensemble: Uuid) -> Result<Vec<Link>> {
        self.managing(caller, ensemble).await?;
        Ok(guests::list(&self.server()?.db, ensemble).await?)
    }

    pub async fn add_guest_link(&self, caller: &Caller, ensemble: Uuid, details: Details) -> Result<NewLink> {
        self.managing(caller, ensemble).await?;
        let details = details.clean()?;
        // 244 random bits.
        let secret = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let by = uuid(&caller.account.id)?;
        let made = guests::insert(&self.server()?.db, ensemble, &hash(&secret), &details, by).await?;
        made.ok_or(Refusal::GuestParts)?;
        // Behind the `#`, no server and no log sees it, and no page it leads to.
        let url = format!("{}/notenwart/guest#{secret}", self.server()?.public_url);
        Ok(NewLink { url, expires_on: details.expires_on })
    }

    /// From now on the link opens nothing.
    pub async fn revoke_guest_link(&self, caller: &Caller, link: Uuid) -> Result<()> {
        let here = self.here(caller).await?;
        let ensemble = guests::ensemble(&self.server()?.db, here.id, link).await?.ok_or(Refusal::UnknownGuestLink)?;
        self.managing(caller, ensemble).await.map_err(|error| match error {
            // Of an ensemble they do not know of, there is no link.
            Error::Refused(Refusal::UnknownEnsemble) => Refusal::UnknownGuestLink.into(),
            error => error,
        })?;
        guests::revoke(&self.server()?.db, link).await?;
        Ok(())
    }

    pub async fn guest(&self, secret: &str, address: Option<IpAddr>) -> Result<GuestView> {
        let link = self.opened(secret, address).await?;
        let parts = guests::shown(&self.server()?.db, link.id).await?;
        Ok(GuestView { link, parts })
    }

    pub async fn guest_file(&self, secret: &str, address: Option<IpAddr>, part: Uuid) -> Result<File> {
        let link = self.opened(secret, address).await?;
        let parts = guests::shown(&self.server()?.db, link.id).await?;
        let part = parts.into_iter().find(|shown| shown.id == part).ok_or(Refusal::UnknownPart)?;
        let (space, document): (SpaceId, DocumentId) = (parsed(&link.space)?, parsed(&part.document)?);
        let organisation = self.server()?.organisations.get(&link.organisation.to_string()).await?;
        let read = tokio::task::spawn_blocking(move || {
            fetching(
                || Acting::new(organisation.lock(), None),
                |workspace| {
                    let hash = workspace.document(&space, &document)?.current().original.hash;
                    workspace.original(&hash)
                },
            )
        });
        let bytes = read.await?.map_err(|error| not_ready(error.into()))?;
        Ok(File { name: part_name(&part.title, &part.label), bytes })
    }

    /// The link behind a secret. One that ended, was revoked or never was looks the same.
    async fn opened(&self, secret: &str, address: Option<IpAddr>) -> Result<Open> {
        let scope = address.map_or_else(|| "address:unknown".to_owned(), address_scope);
        if let Some(refused) = self.server()?.limits.blocked(WRONG.name, &scope).await? {
            return Err(Refusal::Wait(refused.retry_seconds().unwrap_or(60)).into());
        }
        let found = match guests::open(&self.server()?.db, &hash(secret)).await? {
            Some(link) if self.is_active(link.organisation).await? => Some(link),
            _ => None,
        };
        if found.is_none() {
            // The bound is what may be wrong: the last of them stops it.
            self.server()?.limits.record(&WRONG, 1, &Count::new(&scope, Some(TRIES - 1)), STOP, &scope).await?;
        }
        Ok(found.ok_or(Refusal::NoSuchLink)?)
    }

    async fn is_active(&self, organisation: Uuid) -> Result<bool> {
        let identity = &self.server()?.identity;
        let found = async {
            let instance = identity.tenant_instance(organisation).await?;
            identity.tenant(instance, organisation).await
        };
        match found.await {
            Ok(tenant) => Ok(tenant.state.active),
            Err(IdentityError::NotFound(_)) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }
}

fn hash(secret: &str) -> [u8; 32] {
    Sha256Hash::of(secret.as_bytes()).0
}
