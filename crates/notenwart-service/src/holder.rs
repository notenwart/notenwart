// SPDX-License-Identifier: AGPL-3.0-or-later
//! What notenwart keeps about people, for kernoid: it exports and erases accounts, and asks here for the rest.

use std::sync::Arc;

use aktujo_server::Organisations;
use kernoid_accounts::{Identity, IdentityError};
use kernoid_platform::privacy::kernoid_privacy::holder::{
    ArchiveWriter, BoxFuture, DataKind, Erased, HeldBack, Holder, HolderError, Location, Scope, Subject,
};
use notenwart_store::{Db, PgPool, libraries, privacy};
use uuid::Uuid;

use crate::{Error, Place, Result, parsed, people::is_last_admin};

const KIND: &str = "notenwart.player";

/// Ensembles, markings and loans of people.
#[derive(Debug)]
pub struct Music {
    db: PgPool,
    /// Only read.
    identity: Identity,
    organisations: Arc<Organisations>,
}

impl Music {
    pub fn new(db: PgPool, identity: Identity, organisations: Arc<Organisations>) -> Self {
        Self { db, identity, organisations }
    }

    /// Why an account that lives in an organisation that lives stays: it has something that is not its own, or nobody
    /// else could look after the library.
    async fn objection_to(&self, subject: &Subject) -> Result<Option<String>> {
        let (organisation, account) = ids(subject)?;
        match self.identity.account(account).await {
            Ok(found) if !found.removed => {}
            Ok(_) | Err(IdentityError::NotFound(_)) => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        if !self.lives(organisation).await? {
            return Ok(None);
        }
        let loans = privacy::open_loans(&self.db, account).await?;
        if loans > 0 {
            return Ok(Some(format!("printed parts are lent to them ({loans}): take them back first")));
        }
        let Some(library) = libraries::find(&Db::from(self.db.clone()), organisation).await? else { return Ok(None) };
        let organisation = self.organisations.get(&subject.owner).await?;
        let space = parsed(&library.space)?;
        let alone = tokio::task::spawn_blocking(move || -> Result<bool> {
            let Some(person) = Place::Server(organisation.clone()).person_of(&space, &account.to_string())? else {
                return Ok(false);
            };
            is_last_admin(&organisation, &space, &person)
        });
        let alone = alone.await??;
        Ok(alone.then(|| "the only admin of the library: give someone else the role first".to_owned()))
    }

    async fn lives(&self, organisation: Uuid) -> Result<bool> {
        match self.identity.tenant_instance(organisation).await {
            Ok(_) => Ok(true),
            Err(IdentityError::NotFound(_)) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    async fn erase_of(&self, subject: &Subject) -> Result<()> {
        let (organisation, account) = ids(subject)?;
        privacy::erase(&self.db, account).await?;
        if !self.lives(organisation).await? {
            // With an organisation goes its library.
            libraries::remove(&Db::from(self.db.clone()), organisation).await?;
        }
        Ok(())
    }
}

fn ids(subject: &Subject) -> Result<(Uuid, Uuid)> {
    Ok((parsed(&subject.owner)?, parsed(&subject.id)?))
}

impl Holder for Music {
    fn name(&self) -> &str {
        "notenwart"
    }

    fn inventory(&self) -> Vec<DataKind> {
        vec![DataKind {
            kind: KIND.into(),
            purpose:
                "which parts a person gets: ensembles and what they play there; their markings; printed parts lent \
                      to them"
                    .into(),
            basis: "the use of the service".into(),
            location: Location::Server,
            retention: "until the person leaves the ensemble or the account is deleted".into(),
        }]
    }

    fn objection<'a>(
        &'a self,
        subject: &'a Subject,
    ) -> BoxFuture<'a, std::result::Result<Option<HeldBack>, HolderError>> {
        Box::pin(async move {
            let reason = self.objection_to(subject).await?;
            Ok(reason.map(|reason| HeldBack { kind: KIND.into(), reason, until: None }))
        })
    }

    /// Nothing here is an object a hold can name.
    fn objects<'a>(
        &'a self,
        _: &'a Subject,
        _: &'a [String],
    ) -> BoxFuture<'a, std::result::Result<Vec<(String, String)>, HolderError>> {
        Box::pin(std::future::ready(Ok(Vec::new())))
    }

    fn export<'a>(
        &'a self,
        subject: &'a Subject,
        out: &'a mut dyn ArchiveWriter,
    ) -> BoxFuture<'a, std::result::Result<(), HolderError>> {
        Box::pin(async move {
            let (_, account) = ids(subject)?;
            let all = privacy::export(&self.db, account).await.map_err(HolderError::new)?;
            let text = serde_json::to_vec_pretty(&all).map_err(HolderError::new)?;
            out.entry("music.json", &text).map_err(HolderError::new)
        })
    }

    fn erase<'a>(
        &'a self,
        subject: &'a Subject,
        scope: &'a Scope,
    ) -> BoxFuture<'a, std::result::Result<Erased, HolderError>> {
        Box::pin(async move {
            if !scope.includes(KIND) {
                return Ok(Erased::default());
            }
            self.erase_of(subject).await?;
            Ok(Erased { erased: vec![KIND.into()], held: Vec::new() })
        })
    }

    /// Nothing to do: nobody signs in to a restricted account.
    fn restrict<'a>(&'a self, _: &'a Subject, _: bool) -> BoxFuture<'a, std::result::Result<(), HolderError>> {
        Box::pin(std::future::ready(Ok(())))
    }
}

impl From<Error> for HolderError {
    fn from(error: Error) -> Self {
        HolderError::new(error)
    }
}
