// SPDX-License-Identifier: AGPL-3.0-or-later
//! Importing people from a table (`notenwart_core::import` has the rules).

use std::collections::HashMap;

use kernoid_accounts::Address;
use notenwart_core::import::{Known, MAX_ROWS, Outcome, Plan, Row, Standing, plan};
use notenwart_store::{ensembles, instruments};
use uuid::Uuid;

use crate::{Caller, Error, Here, Link, Refusal, Result, Service, uuid};

/// What an import did, or would do.
#[derive(Debug, Clone)]
pub struct Imported {
    /// Whether it was done: not on a trial, nor with a problem in any row.
    pub done: bool,
    /// One for each row.
    pub outcomes: Vec<Outcome>,
    /// How many ensembles are new.
    pub ensembles: usize,
    /// The link of each account that was made, by its row.
    pub links: HashMap<usize, Link>,
}

impl Service {
    /// Imports people with their ensembles and instruments, for an admin; with `trial`, only says what it would do. What
    /// is there already stays as it is, so the same table can be imported again after a failure.
    pub async fn import(&self, caller: &Caller, rows: &[Row], trial: bool) -> Result<Imported> {
        let here = self.as_admin(caller).await?;
        if rows.is_empty() || rows.len() > MAX_ROWS {
            return Err(Refusal::Rows.into());
        }
        let _changing = self.changing.lock().await;
        let known = self.known(&here, rows).await?;
        let plan = plan(rows, &known, address);
        let mut imported = Imported {
            done: false,
            outcomes: plan.outcomes.clone(),
            ensembles: plan.ensembles.len(),
            links: HashMap::new(),
        };
        let making = if plan.outcomes.contains(&Outcome::New) { Some(self.making(&here).await?) } else { None };
        if trial || plan.problems() > 0 {
            return Ok(imported);
        }

        let mut accounts: HashMap<String, Uuid> = known
            .accounts
            .iter()
            .filter_map(|(address, standing)| match standing {
                Standing::Member(account) | Standing::Account(account) => Some((address.clone(), *account)),
                Standing::Elsewhere => None,
            })
            .collect();
        let mut made = Vec::new();
        let mut admitted = Vec::with_capacity(plan.newcomers.len());
        for newcomer in &plan.newcomers {
            let account = match (newcomer.account, &making) {
                (Some(account), _) => account,
                (None, Some(making)) => {
                    let address = Address::parse(&newcomer.address).map_err(|_| Refusal::Address)?;
                    let account = self.make_account(making, &newcomer.name, &address).await?;
                    accounts.insert(newcomer.address.clone(), account);
                    made.push((&newcomer.address, account));
                    account
                }
                (None, None) => return Err(Error::Broken),
            };
            admitted.push((account, newcomer.role));
        }
        self.admit(&here, admitted).await?;
        self.seat(&here, &plan, known.ensembles, &accounts).await?;
        for (of, account) in made {
            let row = rows.iter().position(|row| address(&row.address).as_ref() == Some(of)).ok_or(Error::Broken)?;
            imported.links.insert(row, self.make_link(&here, account).await?);
        }
        imported.done = true;
        Ok(imported)
    }

    /// What the rows refer to.
    async fn known(&self, here: &Here, rows: &[Row]) -> Result<Known> {
        let mut known = Known::default();
        let roles = self.roles(here).await?;
        for row in rows {
            let Ok(address) = Address::parse(row.address.trim()) else { continue };
            if known.accounts.contains_key(address.as_str()) {
                continue;
            }
            if let Some(standing) = self.standing(here, &roles, &address).await? {
                known.accounts.insert(address.as_str().to_owned(), standing);
            }
        }
        for ensemble in ensembles::list(&self.db, here.id, uuid(&here.caller.account.id)?, None).await? {
            known.ensembles.insert(ensemble.name.to_lowercase(), ensemble.id);
        }
        let instruments = instruments::list(&self.db, here.id).await?;
        // A name counts more than another instrument's alias.
        for instrument in &instruments {
            for alias in &instrument.aliases {
                known.instruments.entry(alias.to_lowercase()).or_insert(instrument.id);
            }
        }
        for instrument in &instruments {
            known.instruments.insert(instrument.name.to_lowercase(), instrument.id);
        }
        Ok(known)
    }

    /// Makes the ensembles and puts everyone where they play, all or nothing.
    async fn seat(
        &self,
        here: &Here,
        plan: &Plan,
        mut ensembles: HashMap<String, Uuid>,
        accounts: &HashMap<String, Uuid>,
    ) -> Result<()> {
        let mut tx = self.db.begin().await?;
        for (key, name) in &plan.ensembles {
            ensembles.insert(key.clone(), ensembles::insert(&mut tx, here.id, name, None).await?);
        }
        for seat in &plan.seats {
            let ensemble = *ensembles.get(&seat.ensemble).ok_or(Error::Broken)?;
            let account = *accounts.get(&seat.address).ok_or(Error::Broken)?;
            ensembles::add_member(&mut tx, ensemble, account).await?;
            if let Some((instrument, number)) = seat.plays {
                ensembles::add_plays(&mut tx, ensemble, account, instrument, number).await?;
            }
        }
        tx.commit().await?;
        self.share(here).await;
        Ok(())
    }
}

/// An address as accounts have it.
fn address(text: &str) -> Option<String> {
    Address::parse(text.trim()).ok().map(|address| address.as_str().to_owned())
}
