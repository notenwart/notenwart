// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who asks, and where the library is: with an organisation of a server, whose accounts are kernoid's, or on one device,
//! where there is one person who may do everything and nobody else.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use aktujo_server::{Account, Organisation};
use aktujo_service::{PersonId, Persons, SpaceId, Worker, Workspace};
use notenwart_core::Role;

use crate::{Refusal, Result, role};

/// Who asks, in the place they ask.
#[derive(Debug, Clone)]
pub struct Caller {
    pub place: Place,
    pub account: Account,
}

impl From<aktujo_server::Caller> for Caller {
    fn from(caller: aktujo_server::Caller) -> Self {
        Self { place: Place::Server(caller.organisation), account: caller.account }
    }
}

#[derive(Debug, Clone)]
pub enum Place {
    Server(Arc<Organisation>),
    Device(Arc<Device>),
}

/// The one person's own computer.
#[derive(Debug)]
pub struct Device {
    /// What stands for an organisation in the tables: made once, and by chance.
    organisation: String,
    workspace: Arc<Mutex<Workspace>>,
    worker: Worker,
}

impl Device {
    /// `worker` reads the documents of `workspace`.
    pub fn new(organisation: String, workspace: Arc<Mutex<Workspace>>, worker: Worker) -> Self {
        Self { organisation, workspace, worker }
    }

    /// Ends the work in the background and waits for it: on a thread that may block.
    pub fn stop(&self) {
        self.worker.stop();
    }
}

impl Place {
    /// The id of the organisation.
    pub(crate) fn name(&self) -> &str {
        match self {
            Place::Server(organisation) => organisation.name(),
            Place::Device(device) => &device.organisation,
        }
    }

    /// The organisation of a server, for what takes other people.
    pub(crate) fn server(&self) -> Result<&Arc<Organisation>> {
        match self {
            Place::Server(organisation) => Ok(organisation),
            Place::Device(_) => Err(Refusal::ServerOnly.into()),
        }
    }

    /// The workspace as the server or the device itself, where one may wait.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Workspace> {
        match self {
            Place::Server(organisation) => organisation.lock(),
            // Every command leaves it whole or not at all.
            Place::Device(device) => device.workspace.lock().unwrap_or_else(PoisonError::into_inner),
        }
    }

    /// The persons an account is in the spaces; none on a device, which is its person itself.
    pub(crate) fn persons(&self, account: &str) -> Result<Option<Persons>> {
        match self {
            Place::Server(organisation) => Ok(Some(organisation.persons(account)?)),
            Place::Device(_) => Ok(None),
        }
    }

    /// The person an account is in the library, if any.
    pub(crate) fn person_of(&self, space: &SpaceId, account: &str) -> Result<Option<PersonId>> {
        match self.persons(account)? {
            Some(persons) => Ok(persons.get(space).cloned()),
            None => Ok(Some(self.lock().me(space)?)),
        }
    }

    /// The role of an account in the library; none if it is not in it.
    pub(crate) fn role_of(&self, space: &SpaceId, account: &str) -> Result<Option<Role>> {
        if let Place::Device(_) = self {
            return Ok(Some(Role::Admin));
        }
        let Some(person) = self.person_of(space, account)? else { return Ok(None) };
        let person = person.to_string();
        let members = self.lock().members(space)?;
        Ok(members.iter().find(|member| member.person == person).map(|member| role(&member.role)))
    }

    /// After a change to a document: what it wrote is at the relay already, so nothing is asked there about the others.
    pub(crate) fn written(&self) {
        if let Place::Server(organisation) = self {
            organisation.syncer().written();
        }
    }

    /// Has new documents read.
    pub(crate) fn read(&self) {
        match self {
            Place::Server(organisation) => organisation.worker().wake(),
            Place::Device(device) => device.worker.wake(),
        }
    }
}
