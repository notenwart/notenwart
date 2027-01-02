// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who is in the library, with which role, and the links with which they choose a password.

use std::collections::{BTreeSet, HashMap};

use aktujo_server::{Account, Organisation};
use aktujo_service::{Leaving, PersonId, SpaceId, StreamId};
use kernoid_accounts::{
    Address, IdentityError,
    account::{Account as State, AccountInfo, NewAccount},
    role::Permission,
};
use notenwart_core::{
    Role,
    import::{MAX_ROWS, Standing},
};
use notenwart_store::{
    ensembles::{self, Plays},
    markings,
};
use uuid::Uuid;

use crate::{Caller, Error, Here, Place, Refusal, Result, Service, blocking, role, uuid, valid_name};

/// Someone in the library.
#[derive(Debug, Clone)]
pub struct Person {
    pub account: Uuid,
    pub name: String,
    /// What they sign in with.
    pub address: String,
    pub role: Role,
    /// Whether they can sign in.
    pub active: bool,
    /// The names of the ensembles they are in.
    pub ensembles: Vec<String>,
}

/// Someone to add.
#[derive(Debug, Clone)]
pub struct NewPerson {
    pub name: String,
    pub address: String,
    pub role: Role,
}

/// What to do with people.
#[derive(Debug, Clone, Copy)]
pub enum Change {
    /// For an admin.
    Role(Role),
    /// Into an ensemble, or one more instrument there; what they play already stays.
    Join { ensemble: Uuid, plays: Option<Plays> },
    /// Out of an ensemble; whoever is not in it is left as they are.
    Leave { ensemble: Uuid },
    /// Out of the library, for an admin.
    Remove,
}

/// Who was added.
#[derive(Debug, Clone)]
pub struct Added {
    pub account: Uuid,
    /// For an account that was made: where its password is chosen.
    pub link: Option<Link>,
}

/// Where someone chooses their password, once. Whoever has it has the account: it goes to them only.
#[derive(Debug, Clone)]
pub struct Link {
    pub url: String,
    /// As in RFC 3339.
    pub expires_at: String,
}

/// Where accounts of new people come from: made once for many.
pub(crate) struct Making {
    instance: Uuid,
    tenant: Uuid,
    domains: BTreeSet<String>,
    creator: String,
}

impl Service {
    /// Everyone in the library by name, for those who look after it.
    pub async fn people(&self, caller: &Caller) -> Result<Vec<Person>> {
        self.server()?;
        let here = self.as_staff(caller).await?;
        let accounts = self.accounts(here.id).await?;
        let roles = self.roles(&here).await?;
        let mut names: HashMap<Uuid, Vec<String>> = HashMap::new();
        for membership in ensembles::memberships(&self.db, here.id).await? {
            names.entry(membership.account).or_default().push(membership.name);
        }
        let mut people: Vec<Person> = accounts
            .into_iter()
            .filter_map(|account| {
                Some(Person {
                    role: *roles.get(&account.id)?,
                    account: account.id,
                    name: account.display_name,
                    address: account.address,
                    active: account.active,
                    ensembles: names.remove(&account.id).unwrap_or_default(),
                })
            })
            .collect();
        people.sort_by_cached_key(|person| (person.name.to_lowercase(), person.address.clone()));
        Ok(people)
    }

    /// Adds someone to the library, and makes their account if the organisation has none with the address.
    pub async fn add_person(&self, caller: &Caller, new: NewPerson) -> Result<Added> {
        let here = self.as_admin(caller).await?;
        let display = valid_name(&new.name)?;
        let address = Address::parse(new.address.trim()).map_err(|_| Refusal::Address)?;
        let _changing = self.changing.lock().await;
        let (account, made) = match self.standing(&here, &self.roles(&here).await?, &address).await? {
            Some(Standing::Elsewhere) => return Err(Refusal::AddressInUse.into()),
            Some(Standing::Member(_)) => return Err(Refusal::AlreadyThere.into()),
            Some(Standing::Account(account)) => (account, false),
            None => {
                let making = self.making(&here).await?;
                (self.make_account(&making, &display, &address).await?, true)
            }
        };
        self.admit(&here, vec![(account, new.role)]).await?;
        let link = if made { Some(self.make_link(&here, account).await?) } else { None };
        Ok(Added { account, link })
    }

    /// Changes people of the library, all of them or none.
    pub async fn change_people(&self, caller: &Caller, people: &[Uuid], change: Change) -> Result<()> {
        self.server()?;
        let here = match change {
            Change::Role(_) | Change::Remove => self.as_admin(caller).await?,
            Change::Join { .. } | Change::Leave { .. } => self.as_staff(caller).await?,
        };
        let people: BTreeSet<Uuid> = people.iter().copied().collect();
        if people.is_empty() || people.len() > MAX_ROWS {
            return Err(Refusal::People.into());
        }
        let _changing = self.changing.lock().await;
        let roles = self.roles(&here).await?;
        if !people.iter().all(|account| roles.contains_key(account)) {
            return Err(Refusal::UnknownPerson.into());
        }
        match change {
            Change::Role(role) => self.give_roles(&here, &roles, people, role).await?,
            Change::Remove => {
                if people.contains(&uuid(&caller.account.id)?) {
                    return Err(Refusal::Oneself.into());
                }
                self.let_go(&here, people).await?;
            }
            Change::Join { ensemble, plays } => {
                self.seen(&here, ensemble).await?;
                if let Some(plays) = plays {
                    self.check_plays(&here, &[plays]).await?;
                }
                let mut tx = self.db.begin().await?;
                for account in people {
                    ensembles::add_member(&mut tx, ensemble, account).await?;
                    if let Some(Plays { instrument, number }) = plays {
                        ensembles::add_plays(&mut tx, ensemble, account, instrument, number).await?;
                    }
                }
                tx.commit().await?;
            }
            Change::Leave { ensemble } => {
                self.seen(&here, ensemble).await?;
                let mut tx = self.db.begin().await?;
                for account in people {
                    ensembles::remove_member(&mut tx, ensemble, account).await?;
                }
                tx.commit().await?;
            }
        }
        self.share(&here).await;
        Ok(())
    }

    /// A member leads nothing any more.
    async fn give_roles(
        &self,
        here: &Here,
        roles: &HashMap<Uuid, Role>,
        people: BTreeSet<Uuid>,
        new: Role,
    ) -> Result<()> {
        let stays = |(account, role): (&Uuid, &Role)| *role == Role::Admin && !people.contains(account);
        if new != Role::Admin && !roles.iter().any(stays) {
            return Err(Refusal::LastAdmin.into());
        }
        let (space, staff, given) = (here.space.clone(), here.staff.clone(), people.clone());
        blocking(&here.caller, move |organisation, asker| {
            // Whoever asks comes last: they need their role for the others.
            let (own, others): (Vec<_>, Vec<_>) =
                given.into_iter().map(|account| account.to_string()).partition(|account| *account == asker.id);
            for account in others.iter().chain(&own) {
                let person = organisation.person_of(&space, account)?.ok_or(Refusal::UnknownPerson)?;
                organisation.server()?.act_as(asker)?.give_role(&space, &person, new.id())?;
            }
            keep_staff(organisation, &space, &staff)
        })
        .await?;
        if new == Role::Member {
            for account in people {
                ensembles::stop_leading(&self.db, here.id, account).await?;
            }
        }
        Ok(())
    }

    /// Takes people out of the library and all of its ensembles. Their accounts stay: they are the organisation's.
    async fn let_go(&self, here: &Here, people: BTreeSet<Uuid>) -> Result<()> {
        // First, so that asking again after a failure finds them still there.
        let mut tx = self.db.begin().await?;
        for account in &people {
            ensembles::leave_all(&mut tx, here.id, *account).await?;
            markings::forget(&mut tx, here.id, *account).await?;
        }
        tx.commit().await?;
        let (space, staff) = (here.space.clone(), here.staff.clone());
        blocking(&here.caller, move |organisation, asker| {
            for account in people {
                if let Some(person) = organisation.person_of(&space, &account.to_string())? {
                    organisation.server()?.remove(asker, &space, &person, Leaving::ToSpace)?;
                }
            }
            keep_staff(organisation, &space, &staff)
        })
        .await
    }

    /// A new link for someone in the library to choose a password; one made before does not work any more.
    pub async fn link(&self, caller: &Caller, account: Uuid) -> Result<Link> {
        let here = self.as_admin(caller).await?;
        let space = here.space.clone();
        let role = blocking(caller, move |organisation, _| organisation.role_of(&space, &account.to_string()));
        role.await?.ok_or(Refusal::UnknownPerson)?;
        self.make_link(&here, account).await
    }

    /// Whether someone has made the account theirs, with anything they sign in with.
    async fn is_in_use(&self, here: &Here, account: Uuid) -> Result<bool> {
        let instance = self.server()?.identity.tenant_instance(here.id).await?;
        let events = self.server()?.identity.events();
        let state = events.load::<State>(instance, &account.to_string()).await.map_err(IdentityError::Store)?.state;
        Ok(state.has_password || !state.passkeys.is_empty() || !state.links.is_empty())
    }

    /// A link to an account nobody has used yet is an admin's to make: they made the account, and a link ends after a
    /// day. For any other it takes kernoid's right to manage accounts, and in any case no fewer rights than it has.
    pub(crate) async fn make_link(&self, here: &Here, account: Uuid) -> Result<Link> {
        let asker = self.server()?.identity.rights(here.id, uuid(&here.caller.account.id)?).await?;
        if !asker.holds(Permission::AccountsManage) && self.is_in_use(here, account).await? {
            return Err(Refusal::NeedsAccounts.into());
        }
        // Whoever has the link has the account: it must not be more than one's own.
        if asker.missing(&self.server()?.identity.rights(here.id, account).await?).is_some() {
            return Err(Refusal::HasMoreRights.into());
        }
        let link = self.server()?.identity.make_password_link(account, &here.caller.account.id).await?;
        Ok(Link {
            url: link.url(&format!("{}/login", self.server()?.public_url)),
            expires_at: link.expires_at.to_string(),
        })
    }

    /// The roles of the accounts in the library.
    pub(crate) async fn roles(&self, here: &Here) -> Result<HashMap<Uuid, Role>> {
        if here.is_on_device() {
            return Ok([(uuid(&here.caller.account.id)?, here.role)].into());
        }
        let space = here.space.clone();
        blocking(&here.caller, move |organisation, _| {
            let members = organisation.server()?.members(&space)?.into_iter();
            // Without an account is who came in by an invitation of aktujo's: nobody here.
            let members = members.filter_map(|(account, member)| Some((account?, role(&member.role))));
            members.map(|(account, role)| Ok((uuid(&account)?, role))).collect()
        })
        .await
    }

    /// The accounts people sign in to.
    pub(crate) async fn accounts(&self, tenant: Uuid) -> Result<Vec<AccountInfo>> {
        let accounts = self.server()?.identity.accounts(tenant).await?;
        Ok(accounts.into_iter().filter(is_personal).collect())
    }

    /// Where the account of an address is, if there is one on the server; `roles` are those of the library.
    pub(crate) async fn standing(
        &self,
        here: &Here,
        roles: &HashMap<Uuid, Role>,
        address: &Address,
    ) -> Result<Option<Standing>> {
        let instance = self.server()?.identity.tenant_instance(here.id).await?;
        let Some(id) = self.server()?.identity.contact_holder(instance, address.as_str()).await? else {
            return Ok(None);
        };
        let account = self.server()?.identity.account(id).await?;
        if account.tenant != here.id || !is_personal(&account) {
            return Ok(Some(Standing::Elsewhere));
        }
        Ok(Some(if roles.contains_key(&id) { Standing::Member(id) } else { Standing::Account(id) }))
    }

    /// What it takes to make accounts. An admin of the library may, whatever they may do with accounts that are there:
    /// a new one has no rights, and nobody else's is touched.
    pub(crate) async fn making(&self, here: &Here) -> Result<Making> {
        let domains = self.server()?.identity.tenant_domains(here.id).await?;
        let domains = domains.into_iter().filter(|domain| domain.verified).map(|domain| domain.domain).collect();
        let instance = self.server()?.identity.tenant_instance(here.id).await?;
        Ok(Making { instance, tenant: here.id, domains, creator: here.caller.account.id.clone() })
    }

    pub(crate) async fn make_account(&self, making: &Making, name: &str, address: &Address) -> Result<Uuid> {
        let mut new = NewAccount { display_name: name, ..NewAccount::default() };
        if making.domains.contains(&address.domain().to_string()) {
            new.address = Some(address);
        } else {
            // Not of the organisation: a contact address the admin vouches for, with which they sign in as well.
            new.email = Some((address, true));
        }
        let made = self.server()?.identity.create_account(making.tenant, &new, &making.creator).await;
        match made {
            Ok(account) => Ok(account),
            Err(error) => {
                // Somebody took it since it was looked for.
                let taken = self.server()?.identity.contact_holder(making.instance, address.as_str()).await?.is_some();
                Err(if taken { Refusal::AddressInUse.into() } else { error.into() })
            }
        }
    }

    /// Lets accounts into the library with a role each; whoever is in it already keeps theirs.
    pub(crate) async fn admit(&self, here: &Here, newcomers: Vec<(Uuid, Role)>) -> Result<()> {
        if newcomers.is_empty() {
            return Ok(());
        }
        let mut accounts = Vec::with_capacity(newcomers.len());
        for (id, role) in newcomers {
            let info = self.server()?.identity.account(id).await?;
            let account = Account { id: id.to_string(), name: info.display_name, address: info.address };
            accounts.push((account, role.id().to_owned()));
        }
        let (space, staff) = (here.space.clone(), here.staff.clone());
        blocking(&here.caller, move |organisation, asker| {
            // All or none: one who is there already would keep the others out.
            let there: BTreeSet<String> =
                organisation.server()?.members(&space)?.into_iter().filter_map(|(account, _)| account).collect();
            accounts.retain(|(account, _)| !there.contains(&account.id));
            if !accounts.is_empty() {
                organisation.server()?.add_all(asker, &space, &accounts)?;
            }
            keep_staff(organisation, &space, &staff)
        })
        .await
    }
}

/// Whether a person signs in to it.
fn is_personal(account: &AccountInfo) -> bool {
    !(account.removed || account.shared || account.drive || account.service)
}

pub(crate) fn is_last_admin(organisation: &Organisation, space: &SpaceId, person: &PersonId) -> Result<bool> {
    let members = organisation.lock().members(space)?;
    let mut admins = members.iter().filter(|member| role(&member.role) == Role::Admin);
    Ok(admins.next().is_some_and(|admin| admin.person == person.to_string()) && admins.next().is_none())
}

/// Brings the group of the staff in step with the roles – all of it, so that what failed before is made good.
fn keep_staff(organisation: &Place, space: &SpaceId, staff: &StreamId) -> Result<()> {
    let mut workspace = organisation.lock();
    let mut wanted = BTreeSet::new();
    let mut server = None;
    for member in workspace.members(space)? {
        let person: PersonId = member.person.parse().map_err(|_| Error::Broken)?;
        if member.you {
            // The server itself, which made the group.
            server = Some(person);
        } else if role(&member.role).is_staff() {
            wanted.insert(person);
        }
    }
    let there = workspace.group(space, staff)?.persons.clone();
    for person in wanted.difference(&there) {
        workspace.add_to_group(space, staff, person)?;
    }
    for person in there.difference(&wanted).filter(|person| Some(*person) != server.as_ref()) {
        workspace.remove_from_group(space, staff, person)?;
    }
    drop(workspace);
    organisation.server()?.syncer().wake();
    Ok(())
}
