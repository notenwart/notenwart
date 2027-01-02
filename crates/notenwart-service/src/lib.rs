// SPDX-License-Identifier: AGPL-3.0-or-later
//! What notenwart does for whoever asks, with their role checked in one place: setting up an organisation's library,
//! looking after its people and importing them from a table, its works with their PDFs and parts, its instruments and
//! ensembles. Accounts are kernoid's, the space with its persons and
//! groups is aktujo's, everything else is in `notenwart-store`; `notenwart-api` turns HTTP into calls of this crate.
//!
//! What changes something consists of several steps in several stores: run it to its end, also when whoever asked has gone.

mod ai;
mod catalogue;
mod documents;
mod ensembles;
mod error;
mod guests;
mod holder;
mod import;
mod library;
mod loans;
mod logos;
mod markings;
mod moving;
mod notices;
mod people;
mod pictures;
mod place;
mod programmes;
mod recognition;
mod recordings;
mod sharing;
mod system;
mod works;

use std::{collections::HashSet, sync::Arc};

use aktujo_server::{Account, Organisations, Server};
use aktujo_service::{Reader, SpaceId, StreamId};
use kernoid_accounts::Identity;
use kernoid_platform::{jobs::Queue, limits::Limits};
use notenwart_core::{Language, Role, import::name};
use notenwart_store::{Db, PgPool, ensembles as seats, libraries};
use tokio::sync::{Mutex, Semaphore};
use uuid::Uuid;

use pictures::Pictures;

pub use ai::{Ai, AiSettings, Provider};
pub use aktujo_service::Method;
pub use documents::File;
pub use ensembles::{Candidate, EnsembleDetail, EnsembleMember, EnsembleView, GrantView, MyEnsemble, MyPart, MyWork};
pub use error::{Error, Refusal, Result};
pub use guests::{GuestView, NewLink};
pub use holder::Music;
pub use import::Imported;
pub use library::{LibraryView, Status};
pub use markings::Layer;
pub use moving::{Moved, MovedIn, MovedOut};
pub use notenwart_core as core;
pub use notenwart_core::programmes::{Details as ConcertDetails, Entry};
pub use notenwart_store::{
    ensembles::{Ensemble, Played, Plays},
    guests::{Link as GuestLink, Shown as GuestPart},
    instruments::{Instrument, InstrumentFamily, Written},
    loans::Loan,
    logos::Logo,
    programmes::{Item, Programme},
    recordings::Recording,
    sharing::Granted,
    works::{Cut, Listed, Part, Source, Work},
};
pub use notices::Notices;
pub use people::{Added, Change, Link, NewPerson, Person};
pub use pictures::{Picture, Size};
pub use place::{Caller, Device, Place};
pub use programmes::ProgrammeView;
pub use recognition::Recognition;
pub use recordings::Heard;
pub use sharing::{Filing, Upkeep};
pub use system::{Step, System};
pub use works::{Filter, Suggestions, WorkView};

/// How many PDFs are read, cut or drawn at once: each takes a processor and memory for the whole file.
const DRAWING: usize = 2;

/// notenwart on a running server, or on one device.
#[derive(Debug, Clone)]
pub struct Service {
    db: Db,
    /// None on one device.
    server: Option<Arc<OnServer>>,
    /// Changes to who is in a library go one after the other: they read, decide and write in several stores.
    changing: Arc<Mutex<()>>,
    filing: Filing,
    drawing: Arc<Semaphore>,
    pictures: Pictures,
    /// aktujo's: what reads the documents reads what is none yet, too.
    reader: Arc<Reader>,
    ai: Option<Arc<Ai>>,
    largest_upload: usize,
}

/// What a server has, where there are others.
#[derive(Debug)]
pub(crate) struct OnServer {
    /// The same database, for what there is on a server alone.
    db: PgPool,
    identity: Identity,
    organisations: Arc<Organisations>,
    limits: Limits,
    notices: Notices,
    mail: bool,
    /// The page where a password is chosen is below it.
    public_url: String,
    /// For what is to be done afterwards.
    queue: Queue,
}

/// What the operator decides.
#[derive(Debug)]
pub struct Choices {
    /// The largest PDF, in bytes.
    pub largest_upload: usize,
    /// What looks at first pages besides the rules.
    pub ai: Option<Ai>,
    /// Whether kernoid has a server that takes its mail.
    pub mail: bool,
}

/// The library of whoever asks, and who they are in it.
#[derive(Debug, Clone)]
pub(crate) struct Here {
    pub(crate) caller: Caller,
    pub(crate) id: Uuid,
    pub(crate) space: SpaceId,
    pub(crate) staff: StreamId,
    pub(crate) language: Language,
    pub(crate) role: Role,
    pub(crate) pictures: bool,
    /// The version of the library's logo.
    pub(crate) logo: Option<String>,
}

impl Here {
    /// Whether whoever asks is the only one there is.
    pub(crate) fn is_on_device(&self) -> bool {
        matches!(self.caller.place, Place::Device(_))
    }
}

/// What someone may know of the others in their organisation.
#[derive(Debug, Clone)]
pub struct Known {
    pub account: String,
    /// Whether they may know who else is there: whoever can lead has to.
    pub others: bool,
    /// The accounts whose pictures they are shown besides their own; none: as kernoid has it.
    pictures: Option<HashSet<String>>,
    /// Whether they are told the others' addresses.
    pub addresses: bool,
    library: Option<SpaceId>,
}

impl Known {
    /// Whether all pictures are shown to them that kernoid shows.
    pub fn every_picture(&self) -> bool {
        self.pictures.is_none()
    }

    /// Whether the picture of an account is shown to them.
    pub fn picture(&self, account: &str) -> bool {
        account == self.account || self.pictures.as_ref().is_none_or(|shown| shown.contains(account))
    }

    /// Whether a space, as it is written in a path, is the library. What is not understood is taken for it.
    pub fn is_library(&self, space: &str) -> bool {
        self.library.is_some() && space.parse::<SpaceId>().map_or(true, |space| Some(&space) == self.library.as_ref())
    }
}

impl Service {
    /// On a server. `filing` is the one of the [`Upkeep`], whose jobs `server` runs. None if the accounts are not the
    /// server's own.
    pub fn new(
        db: PgPool,
        server: &Server,
        notices: Notices,
        filing: Filing,
        public_url: &str,
        reader: Arc<Reader>,
        choices: Choices,
    ) -> Option<Self> {
        let kernoid = server.kernoid()?;
        let organisations = server.organisations().clone();
        let server = OnServer {
            db: db.clone(),
            identity: kernoid.state().identity.clone(),
            limits: Limits::new(organisations.db().clone()),
            organisations,
            notices,
            mail: choices.mail,
            public_url: public_url.into(),
            queue: kernoid.queue().clone(),
        };
        Some(Self::with(db.into(), Some(server), filing, reader, choices))
    }

    /// On one device, for the one person there: what takes other people is refused.
    pub fn on_device(db: Db, reader: Arc<Reader>, choices: Choices) -> Self {
        Self::with(db, None, Filing::default(), reader, choices)
    }

    fn with(db: Db, server: Option<OnServer>, filing: Filing, reader: Arc<Reader>, choices: Choices) -> Self {
        Self {
            db,
            server: server.map(Arc::new),
            changing: Arc::default(),
            filing,
            drawing: Arc::new(Semaphore::new(DRAWING)),
            pictures: Pictures::default(),
            reader,
            ai: choices.ai.map(Arc::new),
            largest_upload: choices.largest_upload,
        }
    }

    /// The largest PDF that is taken, in bytes.
    pub fn largest_upload(&self) -> usize {
        self.largest_upload
    }

    /// For what one device does not have.
    pub(crate) fn server(&self) -> Result<&OnServer> {
        Ok(self.server.as_deref().ok_or(Refusal::ServerOnly)?)
    }

    /// The library whoever asks is in.
    pub(crate) async fn here(&self, caller: &Caller) -> Result<Here> {
        let id = uuid(caller.place.name())?;
        let library = libraries::find(&self.db, id).await?.ok_or(Refusal::NotSetUp)?;
        let space: SpaceId = parsed(&library.space)?;
        let role = {
            let (space, account) = (space.clone(), caller.account.id.clone());
            blocking(caller, move |organisation, _| organisation.role_of(&space, &account)).await?
        };
        Ok(Here {
            caller: caller.clone(),
            id,
            space,
            staff: parsed(&library.staff)?,
            language: Language::of_code(&library.language).ok_or(Error::Broken)?,
            role: role.ok_or(Refusal::NotInLibrary)?,
            pictures: library.pictures,
            logo: library.logo,
        })
    }

    /// The same, for an admin.
    pub(crate) async fn as_admin(&self, caller: &Caller) -> Result<Here> {
        let here = self.here(caller).await?;
        if here.role == Role::Admin { Ok(here) } else { Err(Refusal::NeedsAdmin.into()) }
    }

    /// The same, for the staff.
    pub(crate) async fn as_staff(&self, caller: &Caller) -> Result<Here> {
        let here = self.here(caller).await?;
        if here.role.is_staff() { Ok(here) } else { Err(Refusal::NeedsStaff.into()) }
    }

    /// The same, for whoever sees works in full: the staff all of them, leaders those of their ensembles.
    pub(crate) async fn as_reader(&self, caller: &Caller) -> Result<Here> {
        let here = self.here(caller).await?;
        if here.role.can_lead() { Ok(here) } else { Err(Refusal::NeedsLeader.into()) }
    }

    /// What whoever asks may know of the others, for the interfaces that are not notenwart's own.
    pub async fn may_know(&self, caller: &Caller) -> Result<Known> {
        let account = caller.account.id.clone();
        let library = match self.here(caller).await {
            Ok(here) => {
                let others = here.role.can_lead();
                let pictures = if here.pictures { self.shown(&here).await? } else { HashSet::new() };
                let addresses = here.role.is_staff();
                return Ok(Known { account, others, pictures: Some(pictures), addresses, library: Some(here.space) });
            }
            // As kernoid and aktujo have it.
            Err(Error::Refused(Refusal::NotSetUp)) => {
                return Ok(Known { account, others: true, pictures: None, addresses: true, library: None });
            }
            Err(Error::Refused(Refusal::NotInLibrary)) => libraries::find(&self.db, uuid(caller.place.name())?),
            Err(error) => return Err(error),
        };
        let library = library.await?.ok_or(Refusal::NotSetUp)?;
        let library = Some(parsed(&library.space)?);
        Ok(Known { account, others: false, pictures: Some(HashSet::new()), addresses: false, library })
    }

    /// The accounts notenwart shows to whoever asks: everyone in the library to the staff, to whoever leads an ensemble
    /// those in it.
    async fn shown(&self, here: &Here) -> Result<HashSet<String>> {
        if here.role.is_staff() {
            return Ok(self.roles(here).await?.into_keys().map(|account| account.to_string()).collect());
        }
        if !here.role.can_lead() {
            return Ok(HashSet::new());
        }
        let all = seats::list(&self.db, here.id, uuid(&here.caller.account.id)?, None).await?;
        let led: HashSet<Uuid> =
            all.into_iter().filter(|ensemble| ensemble.leads).map(|ensemble| ensemble.id).collect();
        let all = seats::memberships(&self.db, here.id).await?.into_iter();
        Ok(all.filter(|seat| led.contains(&seat.ensemble)).map(|seat| seat.account.to_string()).collect())
    }

    /// Has the space show everything to whom it is for, after a change of members, works, parts or instruments. What
    /// notenwart itself answers goes by the tables, and so at once.
    pub(crate) async fn share(&self, here: &Here) {
        if let Some(server) = &self.server {
            sharing::ask(&server.queue, here.id).await;
        }
    }
}

pub(crate) fn valid_name(text: &str) -> Result<String> {
    name(text).ok_or(Refusal::Name.into())
}

/// A role of the space; one that is not notenwart's – given through aktujo – counts as the least.
pub(crate) fn role(id: &str) -> Role {
    Role::of_id(id).unwrap_or(Role::Member)
}

/// Runs what waits for the space where it may.
pub(crate) async fn blocking<T: Send + 'static>(
    caller: &Caller,
    work: impl FnOnce(&Place, &Account) -> Result<T> + Send + 'static,
) -> Result<T> {
    let caller = caller.clone();
    tokio::task::spawn_blocking(move || work(&caller.place, &caller.account)).await?
}

pub(crate) fn uuid(text: &str) -> Result<Uuid> {
    parsed(text)
}

/// An id as this server wrote it.
pub(crate) fn parsed<T: std::str::FromStr>(text: &str) -> Result<T> {
    text.parse().map_err(|_| Error::Broken)
}
