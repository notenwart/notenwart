// SPDX-License-Identifier: AGPL-3.0-or-later
//! Setting up an organisation's library: the space its music is in, the roles there, and its instruments.

use aktujo_server::{Account, Caller, Organisation};
use aktujo_service::{Audience, Grant, Owners, Right, Role as SpaceRole, SpaceId, SpaceSettings, StreamId, To};
use kernoid_accounts::role::Permission;
use notenwart_core::{Language, Role, instruments::built_in};
use notenwart_store::{instruments, libraries};

use crate::{Error, Refusal, Result, Service, blocking, person_of, uuid, valid_name};

/// The library, for someone in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryView {
    pub name: String,
    pub language: Language,
    pub role: Role,
    /// Whether pictures of people are shown.
    pub pictures: bool,
    /// The version of its logo.
    pub logo: Option<String>,
}

/// Where someone who signed in stands.
#[derive(Debug, Clone)]
pub struct Status {
    pub account: Account,
    /// Whether the organisation has a library.
    pub set_up: bool,
    /// None if they are not in it.
    pub library: Option<LibraryView>,
    /// Whether they may set the library up.
    pub may_set_up: bool,
    /// The largest PDF that is taken, in bytes.
    pub largest_upload: usize,
    /// Whether an AI elsewhere looks at first pages.
    pub ai: bool,
}

impl Service {
    pub async fn status(&self, caller: &Caller) -> Result<Status> {
        let rights = self.identity.rights(uuid(caller.organisation.name())?, uuid(&caller.account.id)?).await?;
        let (set_up, library) = match self.here(caller).await {
            Ok(here) => {
                let space = here.space.clone();
                let name = blocking(caller, move |organisation, _| {
                    let spaces = organisation.lock().spaces()?;
                    Ok(spaces.into_iter().find(|info| info.id == space).and_then(|info| info.name))
                });
                let name = name.await?.unwrap_or_default();
                (
                    true,
                    Some(LibraryView {
                        name,
                        language: here.language,
                        role: here.role,
                        pictures: here.pictures,
                        logo: here.logo,
                    }),
                )
            }
            Err(Error::Refused(Refusal::NotInLibrary)) => (true, None),
            Err(Error::Refused(Refusal::NotSetUp)) => (false, None),
            Err(error) => return Err(error),
        };
        Ok(Status {
            account: caller.account.clone(),
            set_up,
            library,
            may_set_up: !set_up && rights.holds(Permission::TenantManage),
            largest_upload: self.largest_upload,
            ai: self.ai.is_some(),
        })
    }

    /// Sets up the library of the organisation; whoever asks – an administrator of it – becomes its first admin.
    pub async fn set_up(&self, caller: &Caller, title: &str, language: Language) -> Result<()> {
        let title = valid_name(title)?;
        let id = uuid(caller.organisation.name())?;
        if !self.identity.rights(id, uuid(&caller.account.id)?).await?.holds(Permission::TenantManage) {
            return Err(Refusal::NeedsAdministrator.into());
        }
        let _changing = self.changing.lock().await;
        if libraries::find(&self.db, id).await?.is_some() {
            return Err(Refusal::SetUpAlready.into());
        }
        // The library is what the table says, written last: a space from a run that failed before stays unused.
        let made = blocking(caller, move |organisation, account| found(organisation, account, &title, language));
        let (space, staff) = made.await?;
        // Notices to people who chose no language are in the organisation's.
        // kernoid 0.12 accepts only its own languages (en, de); skip setting it for others until kernoid adds them.
        if self.identity.tenant_language(id).await?.is_none()
            && matches!(language, Language::English | Language::German)
        {
            self.identity.set_tenant_language(id, Some(language.code()), &caller.account.id).await?;
        }
        let mut tx = self.db.begin().await?;
        libraries::insert(&mut tx, id, &space.to_string(), &staff.to_string(), language.code()).await?;
        instruments::insert(&mut tx, id, &built_in(language)).await?;
        tx.commit().await?;
        Ok(())
    }
}

/// Founds the space with its roles and the group of its staff, to which alone new documents are shown.
fn found(
    organisation: &Organisation,
    account: &Account,
    title: &str,
    language: Language,
) -> Result<(SpaceId, StreamId)> {
    let space = organisation.found_for(account, title)?;
    let first = person_of(organisation, &space, &account.id)?.ok_or(Error::Broken)?;
    // As the server itself: it keeps the group in step with the roles later, so it has to be able to open it.
    let mut workspace = organisation.lock();
    for role in roles(language) {
        workspace.define_role(&space, role)?;
    }
    let staff = match language {
        Language::English => "Library staff",
        Language::German => "Notenverwaltung",
        Language::Polish => "Bibliotekarze",
    };
    let staff = workspace.make_group(&space, staff, &[first], false)?;
    let settings = SpaceSettings {
        owners: Owners::Space,
        private_documents: false,
        audience: Audience { grants: [Grant::to(To::Group { group: staff.clone() })].into() },
        new_revisions: true,
    };
    workspace.set_settings(&space, settings)?;
    drop(workspace);
    organisation.syncer().wake();
    Ok((space, staff))
}

/// The roles aktujo does not have; `admin` is its own.
fn roles(language: Language) -> [SpaceRole; 3] {
    let staff =
        [Right::Read, Right::Write, Right::Groups, Right::Share, Right::Link, Right::Lock, Right::Unlock, Right::Purge];
    let role = |role: Role, english: &str, german: &str, polish: &str, rights: &[Right]| SpaceRole {
        id: role.id().into(),
        name: match language {
            Language::English => english,
            Language::German => german,
            Language::Polish => polish,
        }
        .into(),
        rights: rights.iter().copied().collect(),
    };
    [
        role(Role::Library, "Library", "Notenverwaltung", "Bibliotekarz", &staff),
        role(Role::Leader, "Leader", "Leitung", "Prowadzący", &[Right::Read]),
        role(Role::Member, "Member", "Mitglied", "Członek", &[Right::Read]),
    ]
}
