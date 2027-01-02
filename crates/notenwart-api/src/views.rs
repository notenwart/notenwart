// SPDX-License-Identifier: AGPL-3.0-or-later
//! What goes over the wire.

use std::collections::BTreeMap;

use notenwart_service as service;
use notenwart_service::core::{self, guests, import, loans, markings, recordings, works::Details};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Why something was not done.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Problem {
    /// To go by, e.g. `needs_admin`.
    pub(crate) code: String,
    /// In words.
    pub(crate) error: String,
}

/// What someone may do in the library; each includes what the ones after it may.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    Admin,
    Library,
    Leader,
    Member,
}

impl From<core::Role> for Role {
    fn from(role: core::Role) -> Self {
        match role {
            core::Role::Admin => Self::Admin,
            core::Role::Library => Self::Library,
            core::Role::Leader => Self::Leader,
            core::Role::Member => Self::Member,
        }
    }
}

impl From<Role> for core::Role {
    fn from(role: Role) -> Self {
        match role {
            Role::Admin => Self::Admin,
            Role::Library => Self::Library,
            Role::Leader => Self::Leader,
            Role::Member => Self::Member,
        }
    }
}

/// The language of the library: of its instruments, roles and groups.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub(crate) enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "de")]
    German,
    #[serde(rename = "pl")]
    Polish,
}

impl From<core::Language> for Language {
    fn from(language: core::Language) -> Self {
        match language {
            core::Language::English => Self::English,
            core::Language::German => Self::German,
            core::Language::Polish => Self::Polish,
        }
    }
}

impl From<Language> for core::Language {
    fn from(language: Language) -> Self {
        match language {
            Language::English => Self::English,
            Language::German => Self::German,
            Language::Polish => Self::Polish,
        }
    }
}

/// Where whoever asks stands.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct StatusView {
    account: AccountView,
    /// Whether the organisation has a library.
    set_up: bool,
    /// Null for someone who is not in it.
    library: Option<LibraryView>,
    /// Whether they may set the library up.
    may_set_up: bool,
    /// The largest PDF that is taken, in bytes.
    largest_upload: usize,
    /// Whether first pages also go to an AI the operator connected.
    ai: bool,
    /// Whether this is notenwart on one device, for one person: what takes other people – accounts, people, guest links, notices,
    /// single parts granted – answers 404 with the code `server_only`.
    local: bool,
}

#[derive(Debug, Serialize, ToSchema)]
struct AccountView {
    id: String,
    name: String,
    /// What they sign in with.
    address: String,
}

/// The library, for someone in it.
#[derive(Debug, Serialize, ToSchema)]
struct LibraryView {
    name: String,
    language: Language,
    /// The role of whoever asks.
    role: Role,
    /// Whether the pictures people chose for their accounts are shown to those who may know them.
    pictures: bool,
    /// The version of its logo, null without one.
    logo: Option<String>,
}

impl From<service::Status> for StatusView {
    fn from(status: service::Status) -> Self {
        let service::Status { account, set_up, library, may_set_up, largest_upload, ai, local } = status;
        Self {
            account: AccountView { id: account.id, name: account.name, address: account.address },
            set_up,
            library: library.map(|library| LibraryView {
                name: library.name,
                language: library.language.into(),
                role: library.role.into(),
                pictures: library.pictures,
                logo: library.logo,
            }),
            may_set_up,
            largest_upload,
            ai,
            local,
        }
    }
}

/// A library to set up.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewLibrary {
    #[schema(min_length = 1, max_length = 120)]
    pub(crate) name: String,
    pub(crate) language: Language,
}

/// What of the library changes.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct ChangedLibrary {
    /// Whether the pictures people chose for their accounts are shown to those who may know them.
    pub(crate) pictures: bool,
}

/// Someone in the library.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PersonView {
    account: Uuid,
    name: String,
    /// What they sign in with.
    address: String,
    role: Role,
    /// Whether they can sign in.
    active: bool,
    /// The names of their ensembles.
    ensembles: Vec<String>,
}

impl From<service::Person> for PersonView {
    fn from(person: service::Person) -> Self {
        let service::Person { account, name, address, role, active, ensembles } = person;
        Self { account, name, address, role: role.into(), active, ensembles }
    }
}

/// Someone to add.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewPerson {
    #[schema(min_length = 1, max_length = 120)]
    name: String,
    address: String,
    role: Role,
}

impl From<NewPerson> for service::NewPerson {
    fn from(new: NewPerson) -> Self {
        Self { name: new.name, address: new.address, role: new.role.into() }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AddedPerson {
    account: Uuid,
    /// Null if they have an account already.
    link: Option<PasswordLink>,
}

impl From<service::Added> for AddedPerson {
    fn from(added: service::Added) -> Self {
        Self { account: added.account, link: added.link.map(Into::into) }
    }
}

/// Where someone chooses their password, once. Whoever has the link has the account.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PasswordLink {
    url: String,
    #[schema(format = "date-time")]
    expires_at: String,
}

impl From<service::Link> for PasswordLink {
    fn from(link: service::Link) -> Self {
        Self { url: link.url, expires_at: link.expires_at }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewRole {
    pub(crate) role: Role,
}

/// People to change, and how.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct ChangedPeople {
    /// Their accounts.
    #[schema(min_items = 1, max_items = 2000)]
    pub(crate) people: Vec<Uuid>,
    pub(crate) change: PeopleChange,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum PeopleChange {
    /// Gives them this role, for an admin.
    Role { role: Role },
    /// Puts them into an ensemble, or has them play one more instrument there.
    Join {
        ensemble: Uuid,
        instrument: Option<Uuid>,
        /// The number of the part; every one if it is missing.
        #[schema(minimum = 1)]
        number: Option<i16>,
    },
    /// Takes them out of an ensemble.
    Leave { ensemble: Uuid },
    /// Takes them out of the library and its ensembles, for an admin. Their accounts stay.
    Remove,
}

impl From<PeopleChange> for service::Change {
    fn from(change: PeopleChange) -> Self {
        match change {
            PeopleChange::Role { role } => Self::Role(role.into()),
            PeopleChange::Join { ensemble, instrument, number } => {
                Self::Join { ensemble, plays: instrument.map(|instrument| service::Plays { instrument, number }) }
            }
            PeopleChange::Leave { ensemble } => Self::Leave { ensemble },
            PeopleChange::Remove => Self::Remove,
        }
    }
}

/// People to import.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct ImportedTable {
    #[schema(min_items = 1, max_items = 2000)]
    pub(crate) rows: Vec<TableRow>,
    /// Only say what would be done.
    #[serde(default)]
    pub(crate) trial: bool,
}

/// One person, or one more ensemble or instrument of theirs.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct TableRow {
    name: String,
    address: String,
    /// `member`, `leader`, `library` or `admin`, also in German and Polish; member if it is missing.
    role: Option<String>,
    /// Made if it is not there.
    ensemble: Option<String>,
    /// By any of its names.
    instrument: Option<String>,
    /// The number of the part; every one if it is missing.
    #[schema(minimum = 1)]
    number: Option<i16>,
}

impl From<TableRow> for import::Row {
    fn from(row: TableRow) -> Self {
        let TableRow { name, address, role, ensemble, instrument, number } = row;
        Self { name, address, role, ensemble, instrument, number }
    }
}

/// What an import did, or would do.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ImportResult {
    done: bool,
    /// One for each row.
    rows: Vec<RowResult>,
    /// How many ensembles are new.
    new_ensembles: usize,
}

#[derive(Debug, Serialize, ToSchema)]
struct RowResult {
    outcome: RowOutcome,
    /// What is wrong with it.
    problem: Option<RowProblem>,
    /// For an account that was made.
    link: Option<PasswordLink>,
}

/// What a row does.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum RowOutcome {
    /// An account is made.
    New,
    /// Someone of the organisation comes into the library.
    Added,
    /// They are in it; their role stays.
    Existing,
    Problem,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum RowProblem {
    NoName,
    BadAddress,
    UnknownRole,
    TwoRoles,
    AddressInUse,
    EnsembleName,
    InstrumentWithoutEnsemble,
    UnknownInstrument,
    NumberWithoutInstrument,
    BadNumber,
}

impl From<import::Problem> for RowProblem {
    fn from(problem: import::Problem) -> Self {
        match problem {
            import::Problem::NoName => Self::NoName,
            import::Problem::BadAddress => Self::BadAddress,
            import::Problem::UnknownRole => Self::UnknownRole,
            import::Problem::TwoRoles => Self::TwoRoles,
            import::Problem::Elsewhere => Self::AddressInUse,
            import::Problem::EnsembleName => Self::EnsembleName,
            import::Problem::InstrumentWithoutEnsemble => Self::InstrumentWithoutEnsemble,
            import::Problem::UnknownInstrument => Self::UnknownInstrument,
            import::Problem::NumberWithoutInstrument => Self::NumberWithoutInstrument,
            import::Problem::BadNumber => Self::BadNumber,
        }
    }
}

impl From<service::Imported> for ImportResult {
    fn from(imported: service::Imported) -> Self {
        let service::Imported { done, outcomes, ensembles, mut links } = imported;
        let rows = outcomes.into_iter().enumerate().map(|(row, outcome)| {
            let (outcome, problem) = match outcome {
                import::Outcome::New => (RowOutcome::New, None),
                import::Outcome::Added => (RowOutcome::Added, None),
                import::Outcome::Existing => (RowOutcome::Existing, None),
                import::Outcome::Problem(problem) => (RowOutcome::Problem, Some(problem.into())),
            };
            RowResult { outcome, problem, link: links.remove(&row).map(Into::into) }
        });
        Self { done, rows: rows.collect(), new_ensembles: ensembles }
    }
}

/// What is known about a work; what is missing or empty is not known.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewWork {
    #[serde(default)]
    #[schema(min_length = 1, max_length = 300, required = true)]
    title: String,
    composer: Option<String>,
    arranger: Option<String>,
    lyricist: Option<String>,
    publisher: Option<String>,
    /// For whom it is, e.g. "Symphonic band" or "SATB".
    instrumentation: Option<String>,
    #[schema(minimum = 1, maximum = 6)]
    difficulty: Option<i16>,
    #[schema(minimum = 0)]
    duration_seconds: Option<i32>,
    /// Where it was bought, under which licence.
    source: Option<String>,
    notes: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    /// Its number at the performing rights society.
    society_number: Option<String>,
    /// Where its paper is.
    archive_location: Option<String>,
}

impl From<NewWork> for Details {
    fn from(new: NewWork) -> Self {
        let NewWork {
            title,
            composer,
            arranger,
            lyricist,
            publisher,
            instrumentation,
            difficulty,
            duration_seconds,
            source,
            notes,
            tags,
            society_number,
            archive_location,
        } = new;
        Self {
            title,
            composer,
            arranger,
            lyricist,
            publisher,
            instrumentation,
            difficulty,
            duration_seconds,
            source,
            notes,
            tags,
            society_number,
            archive_location,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct WorkView {
    id: Uuid,
    title: String,
    composer: Option<String>,
    arranger: Option<String>,
    lyricist: Option<String>,
    publisher: Option<String>,
    instrumentation: Option<String>,
    /// 1 to 6.
    difficulty: Option<i16>,
    duration_seconds: Option<i32>,
    source: Option<String>,
    notes: Option<String>,
    tags: Vec<String>,
    society_number: Option<String>,
    archive_location: Option<String>,
    #[schema(format = "date-time")]
    created_at: String,
    #[schema(format = "date-time")]
    updated_at: String,
}

impl From<service::Work> for WorkView {
    fn from(work: service::Work) -> Self {
        let service::Work { id, details, created_at, updated_at } = work;
        Self {
            id,
            title: details.title,
            composer: details.composer,
            arranger: details.arranger,
            lyricist: details.lyricist,
            publisher: details.publisher,
            instrumentation: details.instrumentation,
            difficulty: details.difficulty,
            duration_seconds: details.duration_seconds,
            source: details.source,
            notes: details.notes,
            tags: details.tags,
            society_number: details.society_number,
            archive_location: details.archive_location,
            created_at,
            updated_at,
        }
    }
}

/// A work in a list.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct WorkEntry {
    id: Uuid,
    title: String,
    composer: Option<String>,
    arranger: Option<String>,
    lyricist: Option<String>,
    publisher: Option<String>,
    instrumentation: Option<String>,
    difficulty: Option<i16>,
    duration_seconds: Option<i32>,
    tags: Vec<String>,
    society_number: Option<String>,
    archive_location: Option<String>,
    #[schema(format = "date-time")]
    updated_at: String,
    /// How many files it has.
    sources: i64,
    /// How many parts it has.
    parts: i64,
}

impl From<service::Listed> for WorkEntry {
    fn from(work: service::Listed) -> Self {
        let service::Listed {
            id,
            title,
            composer,
            arranger,
            lyricist,
            publisher,
            instrumentation,
            difficulty,
            duration_seconds,
            tags,
            society_number,
            archive_location,
            updated_at,
            sources,
            parts,
        } = work;
        Self {
            id,
            title,
            composer,
            arranger,
            lyricist,
            publisher,
            instrumentation,
            difficulty,
            duration_seconds,
            tags,
            society_number,
            archive_location,
            updated_at,
            sources,
            parts,
        }
    }
}

/// A work with its files and parts.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct WorkDetail {
    work: WorkView,
    /// In the order they came.
    sources: Vec<SourceView>,
    /// In the order of the instruments.
    parts: Vec<PartView>,
}

impl From<service::WorkView> for WorkDetail {
    fn from(view: service::WorkView) -> Self {
        Self {
            work: view.work.into(),
            sources: view.sources.into_iter().map(Into::into).collect(),
            parts: view.parts.into_iter().map(Into::into).collect(),
        }
    }
}

/// What was written about works before, the most used first.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct SuggestionsView {
    composers: Vec<String>,
    arrangers: Vec<String>,
    publishers: Vec<String>,
    instrumentations: Vec<String>,
    tags: Vec<String>,
}

impl From<service::Suggestions> for SuggestionsView {
    fn from(all: service::Suggestions) -> Self {
        let service::Suggestions { composers, arrangers, publishers, instrumentations, tags } = all;
        Self { composers, arrangers, publishers, instrumentations, tags }
    }
}

/// A PDF of a work, as it was uploaded.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct SourceView {
    id: Uuid,
    file_name: String,
    /// How many pages it has.
    pages: i32,
    #[schema(format = "date-time")]
    created_at: String,
}

impl From<service::Source> for SourceView {
    fn from(source: service::Source) -> Self {
        Self { id: source.id, file_name: source.file_name, pages: source.pages, created_at: source.created_at }
    }
}

/// Pages of a file, for whoever plays them.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PartView {
    id: Uuid,
    source: Uuid,
    label: String,
    instrument: Option<Uuid>,
    number: Option<i16>,
    /// Pages of the file, from 1, in the order of the part.
    pages: Vec<i32>,
    /// When its PDF was made.
    #[schema(format = "date-time")]
    updated_at: String,
}

impl From<service::Part> for PartView {
    fn from(part: service::Part) -> Self {
        let service::Part { id, source, label, instrument, number, pages, updated_at, .. } = part;
        Self { id, source, label, instrument, number, pages, updated_at }
    }
}

/// A part with what it is of, to play from.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PlayedPart {
    id: Uuid,
    label: String,
    /// How many pages it has.
    pages: usize,
    /// When its PDF was made.
    #[schema(format = "date-time")]
    updated_at: String,
    work: Uuid,
    title: String,
    composer: Option<String>,
    arranger: Option<String>,
}

impl PlayedPart {
    pub(crate) fn new(part: service::Part, work: service::Work) -> Self {
        let service::Part { id, label, pages, updated_at, .. } = part;
        let service::core::works::Details { title, composer, arranger, .. } = work.details;
        Self { id, label, pages: pages.len(), updated_at, work: work.id, title, composer, arranger }
    }
}

/// A part as it is to be cut.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewPart {
    /// A file of the work.
    source: Uuid,
    #[schema(min_length = 1, max_length = 120)]
    label: String,
    instrument: Option<Uuid>,
    /// Which of several parts for the instrument.
    #[schema(minimum = 1)]
    number: Option<i16>,
    /// Pages of the file, from 1, each once, in the order of the part.
    #[schema(min_items = 1)]
    pages: Vec<i32>,
}

impl From<NewPart> for service::Cut {
    fn from(new: NewPart) -> Self {
        let NewPart { source, label, instrument, number, pages } = new;
        Self { source, label, instrument, number, pages }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct InstrumentView {
    id: Uuid,
    name: String,
    /// The name of its family.
    family: String,
    family_id: Uuid,
    /// The key it sounds in, if not C.
    transposition: Option<String>,
    /// Other names it is found by.
    aliases: Vec<String>,
    /// Its place in the family.
    sort: i32,
    /// How many parts and members have it: only without any it can be deleted.
    uses: i64,
}

impl From<service::Instrument> for InstrumentView {
    fn from(instrument: service::Instrument) -> Self {
        let service::Instrument { id, name, family, family_name, transposition, aliases, sort, uses } = instrument;
        Self { id, name, family: family_name, family_id: family, transposition, aliases, sort, uses }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewInstrument {
    #[schema(min_length = 1, max_length = 120)]
    name: String,
    family_id: Uuid,
    #[schema(max_length = 10)]
    transposition: Option<String>,
    #[serde(default)]
    #[schema(max_items = 30)]
    aliases: Vec<String>,
    /// Its place in the family; if it is missing it stays where it is, and a new one comes last.
    sort: Option<i32>,
}

impl From<NewInstrument> for service::Written {
    fn from(new: NewInstrument) -> Self {
        let NewInstrument { name, family_id, transposition, aliases, sort } = new;
        Self { name, family: family_id, transposition, aliases, sort }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct Merge {
    /// The instrument that stays.
    pub(crate) into: Uuid,
}

/// A family of instruments.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct FamilyView {
    id: Uuid,
    name: String,
    sort: i32,
    /// How many instruments are in it: only without any it can be deleted.
    instruments: i64,
}

impl From<service::InstrumentFamily> for FamilyView {
    fn from(family: service::InstrumentFamily) -> Self {
        let service::InstrumentFamily { id, name, sort, instruments } = family;
        Self { id, name, sort, instruments }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewFamily {
    #[schema(min_length = 1, max_length = 120)]
    pub(crate) name: String,
    /// If it is missing it stays where it is, and a new one comes last.
    pub(crate) sort: Option<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EnsembleView {
    id: Uuid,
    name: String,
    description: Option<String>,
    /// An emoji.
    symbol: Option<String>,
    /// As in CSS, `#rrggbb`.
    colour: Option<String>,
    /// The version of its logo, null without one.
    logo: Option<String>,
    /// How many are in it.
    members: i64,
    /// How many works it plays.
    works: i64,
    /// Whether whoever asks leads it.
    leads: bool,
    /// Whether whoever asks may change it, its members and works.
    manages: bool,
}

impl From<service::EnsembleView> for EnsembleView {
    fn from(view: service::EnsembleView) -> Self {
        let service::Ensemble { id, name, description, symbol, colour, logo, members, works, leads, .. } =
            view.ensemble;
        Self { id, name, description, symbol, colour, logo, members, works, leads, manages: view.manages }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewEnsemble {
    #[schema(min_length = 1, max_length = 120)]
    pub(crate) name: String,
    pub(crate) description: Option<String>,
}

/// How an ensemble looks without a logo; what is missing is cleared.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewLook {
    /// An emoji.
    pub(crate) symbol: Option<String>,
    /// As in CSS, `#rrggbb`.
    pub(crate) colour: Option<String>,
}

/// An ensemble whoever asks is in, with the works they have parts of there.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct MyEnsemble {
    ensemble: EnsembleView,
    /// By title.
    works: Vec<MyWork>,
    /// By date, those without one last.
    programmes: Vec<ProgrammeView>,
}

impl From<service::MyEnsemble> for MyEnsemble {
    fn from(mine: service::MyEnsemble) -> Self {
        Self {
            ensemble: mine.view.into(),
            works: mine.works.into_iter().map(Into::into).collect(),
            programmes: mine.programmes.into_iter().map(Into::into).collect(),
        }
    }
}

/// A work with the parts of it that whoever asks sees.
#[derive(Debug, Serialize, ToSchema)]
struct MyWork {
    id: Uuid,
    title: String,
    composer: Option<String>,
    arranger: Option<String>,
    /// In the order of the instruments.
    parts: Vec<MyPart>,
}

impl From<service::MyWork> for MyWork {
    fn from(work: service::MyWork) -> Self {
        let service::MyWork { id, title, composer, arranger, parts } = work;
        Self { id, title, composer, arranger, parts: parts.into_iter().map(Into::into).collect() }
    }
}

#[derive(Debug, Serialize, ToSchema)]
struct MyPart {
    id: Uuid,
    label: String,
    /// How many pages it has.
    pages: i32,
    /// When its PDF was made.
    #[schema(format = "date-time")]
    updated_at: String,
    /// When something was last written on it that whoever asks sees; null if there is nothing.
    #[schema(format = "date-time")]
    marked_at: Option<String>,
}

impl From<service::MyPart> for MyPart {
    fn from(part: service::MyPart) -> Self {
        let service::MyPart { id, label, pages, updated_at, marked_at } = part;
        Self { id, label, pages, updated_at, marked_at }
    }
}

/// A part one member of an ensemble was granted besides those they play.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct GrantView {
    account: Uuid,
    /// Of the member.
    name: String,
    part: Uuid,
    label: String,
    work: Uuid,
    title: String,
}

impl From<service::GrantView> for GrantView {
    fn from(view: service::GrantView) -> Self {
        let service::Granted { account, part, label, work, title } = view.granted;
        Self { account, name: view.name, part, label, work, title }
    }
}

/// An ensemble with who is in it and what it plays.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EnsembleDetail {
    ensemble: EnsembleView,
    /// Those who lead it first, then by name; for whoever does not look after it, themselves alone.
    members: Vec<MemberView>,
    /// By title.
    works: Vec<PlayedWork>,
    /// By date, those without one last.
    programmes: Vec<ProgrammeView>,
}

impl From<service::EnsembleDetail> for EnsembleDetail {
    fn from(detail: service::EnsembleDetail) -> Self {
        Self {
            ensemble: detail.view.into(),
            members: detail.members.into_iter().map(Into::into).collect(),
            works: detail.works.into_iter().map(Into::into).collect(),
            programmes: detail.programmes.into_iter().map(Into::into).collect(),
        }
    }
}

/// Someone in an ensemble.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct MemberView {
    account: Uuid,
    name: String,
    leads: bool,
    plays: Vec<PlaysView>,
}

impl From<service::EnsembleMember> for MemberView {
    fn from(member: service::EnsembleMember) -> Self {
        let service::EnsembleMember { account, name, leads, plays } = member;
        Self { account, name, leads, plays: plays.into_iter().map(Into::into).collect() }
    }
}

/// An instrument someone plays.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub(crate) struct PlaysView {
    instrument: Uuid,
    /// The number of their part; every one if it is missing.
    #[schema(minimum = 1)]
    number: Option<i16>,
}

impl From<service::Plays> for PlaysView {
    fn from(plays: service::Plays) -> Self {
        Self { instrument: plays.instrument, number: plays.number }
    }
}

impl From<PlaysView> for service::Plays {
    fn from(plays: PlaysView) -> Self {
        Self { instrument: plays.instrument, number: plays.number }
    }
}

/// How someone is in an ensemble.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewMember {
    #[serde(default)]
    pub(crate) leads: bool,
    #[serde(default)]
    pub(crate) plays: Vec<PlaysView>,
}

/// A work an ensemble plays.
#[derive(Debug, Serialize, ToSchema)]
struct PlayedWork {
    id: Uuid,
    title: String,
    composer: Option<String>,
    arranger: Option<String>,
    duration_seconds: Option<i32>,
}

impl From<service::Played> for PlayedWork {
    fn from(work: service::Played) -> Self {
        let service::Played { id, title, composer, arranger, duration_seconds } = work;
        Self { id, title, composer, arranger, duration_seconds }
    }
}

/// What is written on a part for one circle of people.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct LayerView {
    /// The ensemble whose players see it; null for one's own.
    ensemble: Option<Uuid>,
    /// Of the ensemble.
    name: Option<String>,
    /// Whether whoever asks may change it.
    edits: bool,
    /// Strokes by page, from 1.
    pages: BTreeMap<u32, Vec<Stroke>>,
    /// Null as long as nobody wrote anything.
    #[schema(format = "date-time")]
    updated_at: Option<String>,
}

impl From<service::Layer> for LayerView {
    fn from(layer: service::Layer) -> Self {
        let service::Layer { ensemble, edits, pages, updated_at } = layer;
        let (ensemble, name) = ensemble.unzip();
        let strokes = |strokes: Vec<markings::Stroke>| strokes.into_iter().map(Into::into).collect();
        let pages = pages.into_iter().map(|(page, on_it)| (page, strokes(on_it))).collect();
        Self { ensemble, name, edits, pages, updated_at }
    }
}

/// Everything someone writes on a part for one circle of people.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewMarkings {
    /// Strokes by page, from 1; at most 5000.
    pages: BTreeMap<u32, Vec<Stroke>>,
    /// The `updated_at` of what it was written on, null if there was nothing.
    pub(crate) since: Option<String>,
}

impl NewMarkings {
    pub(crate) fn pages(self) -> markings::Pages {
        let strokes = |strokes: Vec<Stroke>| strokes.into_iter().map(Into::into).collect();
        self.pages.into_iter().map(|(page, on_it)| (page, strokes(on_it))).collect()
    }
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
struct Stroke {
    tool: StrokeTool,
    /// As in CSS, `#rrggbb`.
    colour: String,
    /// A share of the width of the page, at most 0.05.
    width: f64,
    /// Shares of the page across and down, from its top left corner; at most 2000.
    points: Vec<[f64; 2]>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
enum StrokeTool {
    Pen,
    /// See-through, as on paper.
    Highlighter,
}

impl From<markings::Stroke> for Stroke {
    fn from(stroke: markings::Stroke) -> Self {
        let markings::Stroke { tool, colour, width, points } = stroke;
        let tool = match tool {
            markings::Tool::Pen => StrokeTool::Pen,
            markings::Tool::Highlighter => StrokeTool::Highlighter,
        };
        Self { tool, colour, width, points }
    }
}

impl From<Stroke> for markings::Stroke {
    fn from(stroke: Stroke) -> Self {
        let Stroke { tool, colour, width, points } = stroke;
        let tool = match tool {
            StrokeTool::Pen => markings::Tool::Pen,
            StrokeTool::Highlighter => markings::Tool::Highlighter,
        };
        Self { tool, colour, width, points }
    }
}

/// A recording of a work.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RecordingView {
    id: Uuid,
    work: Uuid,
    #[serde(flatten)]
    details: AboutRecording,
}

impl From<service::Recording> for RecordingView {
    fn from(recording: service::Recording) -> Self {
        let service::Recording { id, work, details, .. } = recording;
        let recordings::Details { title, kind, origin, part, instrument, number, duration_seconds } = details;
        let kind = match kind {
            recordings::Kind::Full => RecordingKind::Full,
            recordings::Kind::Practice => RecordingKind::Practice,
        };
        let origin = match origin {
            recordings::Origin::Recorded => RecordingOrigin::Recorded,
            recordings::Origin::Generated => RecordingOrigin::Generated,
        };
        let details = AboutRecording { title, kind, origin, part, instrument, number, duration_seconds };
        Self { id, work, details }
    }
}

/// What is known about a recording.
#[derive(Debug, Serialize, Deserialize, ToSchema, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct AboutRecording {
    /// 1 to 120 characters.
    title: String,
    #[param(inline)]
    kind: RecordingKind,
    #[param(inline)]
    origin: RecordingOrigin,
    /// The part it is to practise.
    part: Option<Uuid>,
    /// Without a part, the instrument or voice it is to practise.
    instrument: Option<Uuid>,
    /// Which one of them.
    number: Option<i16>,
    duration_seconds: Option<f32>,
}

/// The whole work, or something to practise with.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RecordingKind {
    Full,
    Practice,
}

/// Whether people played it, or a machine.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RecordingOrigin {
    Recorded,
    Generated,
}

impl From<AboutRecording> for recordings::Details {
    fn from(about: AboutRecording) -> Self {
        let AboutRecording { title, kind, origin, part, instrument, number, duration_seconds } = about;
        let kind = match kind {
            RecordingKind::Full => recordings::Kind::Full,
            RecordingKind::Practice => recordings::Kind::Practice,
        };
        let origin = match origin {
            RecordingOrigin::Recorded => recordings::Origin::Recorded,
            RecordingOrigin::Generated => recordings::Origin::Generated,
        };
        Self { title, kind, origin, part, instrument, number, duration_seconds }
    }
}

/// A concert of an ensemble.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ProgrammeView {
    id: Uuid,
    ensemble: Uuid,
    name: String,
    #[schema(format = "date")]
    date: Option<String>,
    /// As `19:30`.
    start_time: Option<String>,
    venue: Option<String>,
    notes: Option<String>,
    /// Works and breaks in the order they are played.
    items: Vec<ItemView>,
}

/// A work, or without one a break with a label.
#[derive(Debug, Serialize, ToSchema)]
struct ItemView {
    work: Option<ItemWork>,
    label: Option<String>,
    /// Of the work or the break.
    duration_seconds: Option<i32>,
    note: Option<String>,
}

/// What a performing rights society wants to know of a work.
#[derive(Debug, Serialize, ToSchema)]
struct ItemWork {
    id: Uuid,
    title: String,
    composer: Option<String>,
    arranger: Option<String>,
    lyricist: Option<String>,
    publisher: Option<String>,
    society_number: Option<String>,
}

impl From<service::ProgrammeView> for ProgrammeView {
    fn from(view: service::ProgrammeView) -> Self {
        let service::Programme { id, ensemble, details } = view.programme;
        let service::ConcertDetails { name, date, start_time, venue, notes } = details;
        let items = view.items.into_iter().map(Into::into).collect();
        Self { id, ensemble, name, date, start_time, venue, notes, items }
    }
}

impl From<service::Item> for ItemView {
    fn from(item: service::Item) -> Self {
        let work = item.work.map(|id| ItemWork {
            id,
            title: item.title.unwrap_or_default(),
            composer: item.composer,
            arranger: item.arranger,
            lyricist: item.lyricist,
            publisher: item.publisher,
            society_number: item.society_number,
        });
        Self { work, label: item.label, duration_seconds: item.duration_seconds, note: item.note }
    }
}

/// What is known about a concert; what is missing is cleared.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewProgramme {
    #[schema(min_length = 1, max_length = 120)]
    name: String,
    #[schema(format = "date")]
    date: Option<String>,
    /// As `19:30`.
    start_time: Option<String>,
    #[schema(max_length = 200)]
    venue: Option<String>,
    notes: Option<String>,
}

impl From<NewProgramme> for service::ConcertDetails {
    fn from(new: NewProgramme) -> Self {
        let NewProgramme { name, date, start_time, venue, notes } = new;
        Self { name, date, start_time, venue, notes }
    }
}

/// Everything played at a concert, in its order.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewOrder {
    #[schema(max_items = 200)]
    pub(crate) items: Vec<NewItem>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum NewItem {
    /// A work; one the ensemble does not have yet becomes its own.
    Work { work: Uuid, note: Option<String> },
    /// An interval or a speech.
    Break { label: String, duration_seconds: Option<i32>, note: Option<String> },
}

impl From<NewItem> for service::Entry {
    fn from(item: NewItem) -> Self {
        match item {
            NewItem::Work { work, note } => Self::Work { work, note },
            NewItem::Break { label, duration_seconds, note } => Self::Break { label, duration_seconds, note },
        }
    }
}

/// Someone who can be put into an ensemble.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CandidateView {
    account: Uuid,
    name: String,
}

impl From<service::Candidate> for CandidateView {
    fn from(candidate: service::Candidate) -> Self {
        Self { account: candidate.account, name: candidate.name }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct GivenWorks {
    pub(crate) works: Vec<Uuid>,
}

/// Where the text of a page came from.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum Method {
    /// The PDF's own text.
    TextLayer,
    /// The page is a picture that was read.
    Ocr,
    /// There is none.
    None,
}

/// What the first page of a PDF says, for a person to check.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RecognitionView {
    method: Method,
    /// Whether an AI looked at the page as well.
    ai: bool,
    title: Option<String>,
    subtitle: Option<String>,
    composer: Option<String>,
    arranger: Option<String>,
    lyricist: Option<String>,
    publisher: Option<String>,
    /// The part as printed.
    part: Option<String>,
    /// The instrument of the library it is for.
    instrument: Option<Uuid>,
    number: Option<i16>,
    /// Only an AI reads the first staff.
    clef: Option<String>,
    key: Option<String>,
    time_signature: Option<String>,
}

impl From<service::Recognition> for RecognitionView {
    fn from(read: service::Recognition) -> Self {
        let fields = read.fields;
        Self {
            method: match read.method {
                service::Method::TextLayer => Method::TextLayer,
                service::Method::Ocr => Method::Ocr,
                service::Method::None => Method::None,
            },
            ai: read.ai,
            title: fields.title,
            subtitle: fields.subtitle,
            composer: fields.composer,
            arranger: fields.arranger,
            lyricist: fields.lyricist,
            publisher: fields.publisher,
            part: fields.part,
            instrument: fields.instrument,
            number: fields.number,
            clef: fields.clef,
            key: fields.key,
            time_signature: fields.time_signature,
        }
    }
}

/// Pages of a file that seem to be one part.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ProposalView {
    /// What is at the top of its first page; null for pages before the first that names a part.
    printed: Option<String>,
    instrument: Option<Uuid>,
    number: Option<i16>,
    /// A score, not one instrument.
    score: bool,
    /// From 1.
    pages: Vec<u32>,
}

impl From<core::recognition::Proposal> for ProposalView {
    fn from(proposal: core::recognition::Proposal) -> Self {
        let core::recognition::Proposal { printed, instrument, number, score, pages } = proposal;
        Self { printed, instrument, number, score, pages }
    }
}

/// Something lent from the archive.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct LoanView {
    id: Uuid,
    work: Uuid,
    /// Of the work.
    title: String,
    item: String,
    quantity: i32,
    /// The account, if whoever borrowed it has one here.
    borrower: Option<Uuid>,
    /// Their name when it was lent.
    borrower_name: String,
    #[schema(format = "date")]
    lent_on: String,
    #[schema(format = "date")]
    due_on: Option<String>,
    #[schema(format = "date")]
    returned_on: Option<String>,
    note: Option<String>,
}

impl From<service::Loan> for LoanView {
    fn from(loan: service::Loan) -> Self {
        let service::Loan { id, work, title, item, quantity, borrower, borrower_name, lent_on, .. } = loan;
        let service::Loan { due_on, returned_on, note, .. } = loan;
        Self { id, work, title, item, quantity, borrower, borrower_name, lent_on, due_on, returned_on, note }
    }
}

/// Something to lend.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewLoan {
    /// As on the paper: "Trompete 2", "complete set"; 1 to 120 characters.
    item: String,
    /// 1 to 999 copies.
    #[serde(default = "one")]
    quantity: i32,
    /// Someone in the library.
    borrower: Option<Uuid>,
    /// Or the name of someone else.
    borrower_name: Option<String>,
    /// Today, if it is missing.
    #[schema(format = "date")]
    lent_on: Option<String>,
    #[schema(format = "date")]
    due_on: Option<String>,
    #[schema(format = "date")]
    returned_on: Option<String>,
    /// At most 300 characters.
    note: Option<String>,
}

fn one() -> i32 {
    1
}

impl From<NewLoan> for loans::Details {
    fn from(new: NewLoan) -> Self {
        let NewLoan { item, quantity, borrower, borrower_name, lent_on, due_on, returned_on, note } = new;
        Self { item, quantity, borrower, borrower_name, lent_on, due_on, returned_on, note }
    }
}

/// A link for someone without an account.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct GuestLinkView {
    id: Uuid,
    /// Whom it is for.
    name: String,
    /// How many parts it shows.
    parts: i64,
    /// The last day it works.
    #[schema(format = "date")]
    expires_on: String,
    expired: bool,
    revoked: bool,
    #[schema(format = "date")]
    last_used_on: Option<String>,
}

impl From<service::GuestLink> for GuestLinkView {
    fn from(link: service::GuestLink) -> Self {
        let service::GuestLink { id, name, parts, expires_on, expired, revoked, last_used_on, .. } = link;
        Self { id, name, parts, expires_on, expired, revoked, last_used_on }
    }
}

/// A link to make.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewGuestLink {
    /// Whom it is for: 1 to 120 characters.
    name: String,
    /// 1 to 200 parts of works the ensemble plays.
    parts: Vec<Uuid>,
    /// The last day it works, at most 366 days from now.
    #[schema(format = "date")]
    expires_on: String,
}

impl From<NewGuestLink> for guests::Details {
    fn from(NewGuestLink { name, parts, expires_on }: NewGuestLink) -> Self {
        Self { name, parts, expires_on }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct NewGuestLinkView {
    /// To pass on: whoever has it sees the parts.
    url: String,
    #[schema(format = "date")]
    expires_on: String,
}

impl From<service::NewLink> for NewGuestLinkView {
    fn from(service::NewLink { url, expires_on }: service::NewLink) -> Self {
        Self { url, expires_on }
    }
}

/// What a guest sees.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct GuestView {
    /// Whom the link is for.
    name: String,
    ensemble: String,
    #[schema(format = "date")]
    expires_on: String,
    /// By work.
    parts: Vec<GuestPart>,
}

#[derive(Debug, Serialize, ToSchema)]
struct GuestPart {
    id: Uuid,
    label: String,
    title: String,
    composer: Option<String>,
    arranger: Option<String>,
    pages: i32,
}

impl From<service::GuestView> for GuestView {
    fn from(service::GuestView { link, parts }: service::GuestView) -> Self {
        let part = |part: service::GuestPart| {
            let service::GuestPart { id, label, title, composer, arranger, pages, .. } = part;
            GuestPart { id, label, title, composer, arranger, pages }
        };
        Self {
            name: link.name,
            ensemble: link.ensemble,
            expires_on: link.expires_on,
            parts: parts.into_iter().map(part).collect(),
        }
    }
}

/// A step of setting a library up.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum StepName {
    Logo,
    Instruments,
    Ensembles,
    People,
    Music,
    Mail,
    Notice,
    Backups,
}

impl From<service::Step> for StepName {
    fn from(step: service::Step) -> Self {
        match step {
            service::Step::Logo => Self::Logo,
            service::Step::Instruments => Self::Instruments,
            service::Step::Ensembles => Self::Ensembles,
            service::Step::People => Self::People,
            service::Step::Music => Self::Music,
            service::Step::Mail => Self::Mail,
            service::Step::Notice => Self::Notice,
            service::Step::Backups => Self::Backups,
        }
    }
}

impl From<StepName> for service::Step {
    fn from(step: StepName) -> Self {
        match step {
            StepName::Logo => Self::Logo,
            StepName::Instruments => Self::Instruments,
            StepName::Ensembles => Self::Ensembles,
            StepName::People => Self::People,
            StepName::Music => Self::Music,
            StepName::Mail => Self::Mail,
            StepName::Notice => Self::Notice,
            StepName::Backups => Self::Backups,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct StepDone {
    pub(crate) done: bool,
}

#[derive(Debug, Serialize, ToSchema)]
struct StepView {
    step: StepName,
    done: bool,
    /// Not every library needs it.
    optional: bool,
    /// Admins tick it; the others are seen from the data.
    ticked: bool,
}

/// What the server can do and how much the library holds.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct SystemView {
    version: &'static str,
    public_url: String,
    /// Whether mail can be sent.
    mail: bool,
    /// Whether scans are read.
    ocr: bool,
    /// Whether an AI elsewhere looks at first pages.
    ai: bool,
    /// In bytes.
    largest_upload: usize,
    people: usize,
    ensembles: i64,
    works: i64,
    parts: i64,
    recordings: i64,
    steps: Vec<StepView>,
}

impl From<service::System> for SystemView {
    fn from(system: service::System) -> Self {
        let step = |(step, done): (service::Step, bool)| StepView {
            step: step.into(),
            done,
            optional: step.is_optional(),
            ticked: step.ticked().is_some(),
        };
        Self {
            version: env!("CARGO_PKG_VERSION"),
            public_url: system.public_url,
            mail: system.mail,
            ocr: system.ocr,
            ai: system.ai,
            largest_upload: system.largest_upload,
            people: system.people,
            ensembles: system.holds.ensembles,
            works: system.holds.works,
            parts: system.holds.parts,
            recordings: system.holds.recordings,
            steps: system.steps.into_iter().map(step).collect(),
        }
    }
}
