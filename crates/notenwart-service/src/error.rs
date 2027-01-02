// SPDX-License-Identifier: AGPL-3.0-or-later

use aktujo_server::ServerError;
use aktujo_service::AppError;
use kernoid_accounts::IdentityError;
use notenwart_core::{guests, loans, pdf::PdfError, programmes, works::Wrong};

pub type Result<T> = std::result::Result<T, Error>;

/// Why something was not done, for whoever asked: each has a code that programs – the web app too – go by.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("the organisation has no library yet")]
    NotSetUp,
    #[error("the organisation has a library already")]
    SetUpAlready,
    #[error("you are not in the library of the organisation")]
    NotInLibrary,
    #[error("this takes the role admin in the library")]
    NeedsAdmin,
    #[error("this takes the role admin or library in the library")]
    NeedsStaff,
    #[error("this takes an administrator of the organisation")]
    NeedsAdministrator,
    #[error("the account is in use: a link to it takes the right to manage the organisation's accounts")]
    NeedsAccounts,
    #[error("the account has rights you do not have")]
    HasMoreRights,
    #[error("the library would be left without an admin")]
    LastAdmin,
    #[error("nobody takes themselves out of the library")]
    Oneself,
    #[error("there is no such person in the library")]
    UnknownPerson,
    #[error("they are in the library already")]
    AlreadyThere,
    #[error("this is no name: 1 to 120 characters")]
    Name,
    #[error("this is no address")]
    Address,
    #[error("the address is in use at this server by somebody else")]
    AddressInUse,
    #[error("one import has 1 to 2000 rows")]
    Rows,
    #[error("there is no logo")]
    NoLogo,
    #[error("this is no picture: PNG, JPEG or WebP of at most 1 MiB")]
    NoPicture,
    #[error("a symbol is an emoji, a colour as #1d2b45")]
    Look,
    #[error("one change is for 1 to 2000 people")]
    People,
    #[error("this takes the role leader, library or admin in the library")]
    NeedsLeader,
    #[error("this takes leading the ensemble, or the role admin or library in the library")]
    NeedsLeading,
    #[error("whoever leads an ensemble has the role leader, library or admin in the library")]
    MembersDoNotLead,
    #[error("there is no such work")]
    UnknownWork,
    #[error("there is no such file")]
    UnknownSource,
    #[error("the file has no such page")]
    UnknownPage,
    #[error("there is no such part")]
    UnknownPart,
    #[error("there is no such instrument")]
    UnknownInstrument,
    #[error("there is no such family of instruments")]
    UnknownFamily,
    #[error("there is no such ensemble")]
    UnknownEnsemble,
    #[error("the work has no such file")]
    NoSuchSource,
    #[error("the library has no such instrument")]
    NoSuchInstrument,
    #[error("the library has no such family of instruments")]
    NoSuchFamily,
    #[error("there is one with this name already")]
    NameTaken,
    #[error("it is in use")]
    InUse,
    #[error("an instrument is not merged into itself")]
    IntoItself,
    #[error("this is no title: 1 to 300 characters")]
    Title,
    #[error("a difficulty is 1 to 6")]
    Difficulty,
    #[error("a duration is not negative")]
    Duration,
    #[error("this is no label: 1 to 120 characters")]
    Label,
    #[error("numbers of parts start at 1")]
    Number,
    #[error("a part has at least one page of its file, and none twice")]
    Pages,
    /// The rule says they see it, the space not yet.
    #[error("this is being prepared for you: try again in a moment")]
    NotReady,
    #[error("the file is still being read: try again in a while")]
    NotRead,
    #[error("the text of the file cannot be read")]
    Unreadable,
    #[error("the ensemble plays no work with this part, or they are not in it")]
    NotGrantable,
    #[error("somebody has written here meanwhile: look at it again")]
    Changed,
    #[error("a part has at most 5000 strokes of 1 to 2000 points on its pages, at most 0.05 wide")]
    Markings,
    #[error("there is no such recording")]
    UnknownRecording,
    #[error("this is no audio file: MP3, M4A, AAC, WAV, FLAC, Ogg, Opus, WebM or AIFF")]
    NotAudio,
    #[error("the file ends before")]
    Beyond,
    #[error("there is no such loan")]
    UnknownLoan,
    #[error("say what is lent, in 1 to 120 characters, 1 to 999 copies of it, and a note of at most 300 characters")]
    Loan,
    #[error("say who borrows it: someone in the library, or a name of at most 120 characters")]
    Borrower,
    #[error("printed parts of the work are lent: take them back first")]
    Lent,
    #[error("this step is seen from the data; nobody ticks it")]
    Step,
    #[error("there is no such guest link")]
    UnknownGuestLink,
    #[error("a guest link has 1 to 200 parts of works the ensemble plays, and ends within a year")]
    GuestParts,
    #[error("this link does not work, or not any more")]
    NoSuchLink,
    /// Seconds.
    #[error("too many links that do not work: try again in {0} seconds")]
    Wait(u64),
    #[error("there is no such programme")]
    UnknownProgramme,
    #[error("a date is written as 2027-04-25")]
    Date,
    #[error("a time is written as 19:30")]
    Time,
    #[error("a venue has at most 200 characters")]
    Venue,
    #[error(
        "a programme has at most 200 works and breaks: no work twice, every break with a label and at most a day long, notes of at most 300 characters"
    )]
    Items,
    #[error("there is no such single part")]
    UnknownGrant,
    #[error("a key has at most 10 characters")]
    Key,
    #[error("an instrument has at most 30 other names of at most 120 characters")]
    Aliases,
    #[error("someone plays the same twice")]
    PlaysTwice,
    /// The name it was uploaded with.
    #[error("the work has this file already, as {0}")]
    UploadedAlready(String),
    /// What is wrong with it.
    #[error("this is no PDF that can be read: {0}")]
    NotPdf(String),
    #[error("there is nobody else here: this takes notenwart on a server")]
    ServerOnly,
    #[error("a library is read into one without works and ensembles")]
    NotEmpty,
    #[error("this is no library that notenwart exported, or it is damaged")]
    NoLibrary,
    #[error("the library is of another notenwart, which writes it differently: use the same version at both places")]
    OtherFormat,
    #[error("the library, or one that names the same things, is at this server already")]
    HereAlready,
    #[error("files of the library are not here yet")]
    FilesMissing,
    #[error("the file is damaged: it is not the one that was announced")]
    Damaged,
    /// What the accounts say.
    #[error("{0}")]
    Accounts(String),
}

impl Refusal {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotSetUp => "not_set_up",
            Self::SetUpAlready => "set_up_already",
            Self::NotInLibrary => "not_in_library",
            Self::NeedsAdmin => "needs_admin",
            Self::NeedsStaff => "needs_staff",
            Self::NeedsAdministrator => "needs_administrator",
            Self::NeedsAccounts => "needs_accounts",
            Self::HasMoreRights => "has_more_rights",
            Self::LastAdmin => "last_admin",
            Self::Oneself => "oneself",
            Self::UnknownPerson => "unknown_person",
            Self::AlreadyThere => "already_there",
            Self::Name => "name",
            Self::Address => "address",
            Self::AddressInUse => "address_in_use",
            Self::Rows => "rows",
            Self::People => "people",
            Self::NoLogo => "no_logo",
            Self::NoPicture => "no_picture",
            Self::Look => "look",
            Self::NeedsLeader => "needs_leader",
            Self::NeedsLeading => "needs_leading",
            Self::MembersDoNotLead => "members_do_not_lead",
            Self::UnknownWork => "unknown_work",
            Self::UnknownSource => "unknown_source",
            Self::UnknownPage => "unknown_page",
            Self::UnknownPart => "unknown_part",
            Self::UnknownInstrument => "unknown_instrument",
            Self::UnknownFamily => "unknown_family",
            Self::UnknownEnsemble => "unknown_ensemble",
            Self::NoSuchSource => "no_such_source",
            Self::NoSuchInstrument => "no_such_instrument",
            Self::NoSuchFamily => "no_such_family",
            Self::NameTaken => "name_taken",
            Self::InUse => "in_use",
            Self::IntoItself => "into_itself",
            Self::Title => "title",
            Self::Difficulty => "difficulty",
            Self::Duration => "duration",
            Self::Label => "label",
            Self::Number => "number",
            Self::Pages => "pages",
            Self::NotReady => "not_ready",
            Self::NotRead => "not_read",
            Self::Unreadable => "unreadable",
            Self::NotGrantable => "not_grantable",
            Self::Changed => "changed",
            Self::Markings => "markings",
            Self::UnknownRecording => "unknown_recording",
            Self::NotAudio => "not_audio",
            Self::Beyond => "beyond",
            Self::UnknownLoan => "unknown_loan",
            Self::Loan => "loan",
            Self::Borrower => "borrower",
            Self::Lent => "lent",
            Self::Step => "step",
            Self::UnknownGuestLink => "unknown_guest_link",
            Self::GuestParts => "guest_parts",
            Self::NoSuchLink => "no_such_link",
            Self::Wait(_) => "wait",
            Self::UnknownProgramme => "unknown_programme",
            Self::Date => "date",
            Self::Time => "time",
            Self::Venue => "venue",
            Self::Items => "items",
            Self::UnknownGrant => "unknown_grant",
            Self::Key => "key",
            Self::Aliases => "aliases",
            Self::PlaysTwice => "plays_twice",
            Self::UploadedAlready(_) => "uploaded_already",
            Self::NotPdf(_) => "not_pdf",
            Self::ServerOnly => "server_only",
            Self::NotEmpty => "not_empty",
            Self::NoLibrary => "no_library",
            Self::OtherFormat => "other_format",
            Self::HereAlready => "here_already",
            Self::FilesMissing => "files_missing",
            Self::Damaged => "damaged",
            Self::Accounts(_) => "accounts",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    Server(#[from] ServerError),
    #[error("the accounts: {0}")]
    Accounts(IdentityError),
    #[error("the database: {0}")]
    Database(#[from] notenwart_store::Error),
    #[error("an id in the tables is none")]
    Broken,
    #[error("the jobs: {0}")]
    Jobs(String),
    #[error("telling people: {0}")]
    Notify(#[from] kernoid_platform::notify::NotifyError),
    #[error("the limits: {0}")]
    Limits(#[from] kernoid_platform::limits::LimitError),
    #[error("the server is still starting")]
    NotYet,
    #[error("the server is stopping")]
    Stopped,
    #[error("{0} documents are not shown to whom they are for; the log says which")]
    NotShown(usize),
    #[error("a task of the server stopped: {0}")]
    Task(#[from] tokio::task::JoinError),
    #[error("writing a library: {0}")]
    Write(#[from] std::io::Error),
}

impl From<AppError> for Error {
    fn from(error: AppError) -> Self {
        Self::Server(error.into())
    }
}

impl From<Wrong> for Error {
    fn from(wrong: Wrong) -> Self {
        let refusal = match wrong {
            Wrong::Title => Refusal::Title,
            Wrong::Difficulty => Refusal::Difficulty,
            Wrong::Duration => Refusal::Duration,
            Wrong::Label => Refusal::Label,
            Wrong::Number => Refusal::Number,
            Wrong::Pages => Refusal::Pages,
        };
        refusal.into()
    }
}

impl From<programmes::Wrong> for Error {
    fn from(wrong: programmes::Wrong) -> Self {
        let refusal = match wrong {
            programmes::Wrong::Name => Refusal::Name,
            programmes::Wrong::Date => Refusal::Date,
            programmes::Wrong::Time => Refusal::Time,
            programmes::Wrong::Venue => Refusal::Venue,
            programmes::Wrong::Items => Refusal::Items,
        };
        refusal.into()
    }
}

impl From<loans::Wrong> for Error {
    fn from(wrong: loans::Wrong) -> Self {
        let refusal = match wrong {
            loans::Wrong::Item => Refusal::Loan,
            loans::Wrong::Borrower => Refusal::Borrower,
            loans::Wrong::Date => Refusal::Date,
        };
        refusal.into()
    }
}

impl From<guests::Wrong> for Error {
    fn from(wrong: guests::Wrong) -> Self {
        let refusal = match wrong {
            guests::Wrong::Name => Refusal::Name,
            guests::Wrong::Parts => Refusal::GuestParts,
            guests::Wrong::Date => Refusal::Date,
        };
        refusal.into()
    }
}

impl From<PdfError> for Error {
    fn from(error: PdfError) -> Self {
        match error {
            PdfError::NoSuchPage(_) => Refusal::Pages.into(),
            error => Refusal::NotPdf(error.to_string()).into(),
        }
    }
}

/// What whoever asked can do something about is a refusal.
impl From<IdentityError> for Error {
    fn from(error: IdentityError) -> Self {
        match error {
            IdentityError::At { error, .. } => (*error).into(),
            IdentityError::AddressTaken(_) | IdentityError::Exists(_) => Refusal::AddressInUse.into(),
            IdentityError::Refused(_) | IdentityError::AccountDeactivated => {
                Refusal::Accounts(error.to_string()).into()
            }
            error => Self::Accounts(error),
        }
    }
}
