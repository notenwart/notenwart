// SPDX-License-Identifier: AGPL-3.0-or-later
//! How the API says no.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use notenwart_service::{Error, Refusal};

use crate::views::Problem;

pub(crate) type Answer<T> = Result<T, Refused>;

/// An answer that is no success. Boxed: every handler's result has room for it.
#[derive(Debug)]
pub(crate) struct Refused(Box<Response>);

impl Refused {
    pub(crate) fn new(status: StatusCode, code: &str, error: String) -> Self {
        Self(Box::new((status, Json(Problem { code: code.into(), error })).into_response()))
    }
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        *self.0
    }
}

impl From<Error> for Refused {
    fn from(error: Error) -> Self {
        match error {
            Error::Refused(refusal) => Self::new(status(&refusal), refusal.code(), refusal.to_string()),
            // As aktujo's API answers; what is the server's own fault goes to the log there.
            Error::Server(error) => Self(Box::new(error.into_response())),
            error => {
                tracing::error!(%error, "a request was not answered");
                let said = "something went wrong at the server".to_owned();
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "server", said)
            }
        }
    }
}

fn status(refusal: &Refusal) -> StatusCode {
    match refusal {
        Refusal::NotInLibrary
        | Refusal::NeedsAdmin
        | Refusal::NeedsStaff
        | Refusal::NeedsLeader
        | Refusal::NeedsLeading
        | Refusal::NeedsAdministrator
        | Refusal::NeedsAccounts
        | Refusal::HasMoreRights => StatusCode::FORBIDDEN,
        Refusal::UnknownPerson
        | Refusal::UnknownWork
        | Refusal::UnknownSource
        | Refusal::UnknownPage
        | Refusal::UnknownPart
        | Refusal::UnknownGrant
        | Refusal::NoLogo
        | Refusal::UnknownProgramme
        | Refusal::UnknownRecording
        | Refusal::UnknownGuestLink
        | Refusal::NoSuchLink
        | Refusal::UnknownLoan
        | Refusal::UnknownInstrument
        | Refusal::UnknownFamily
        | Refusal::UnknownEnsemble
        | Refusal::ServerOnly => StatusCode::NOT_FOUND,
        Refusal::NotSetUp
        | Refusal::SetUpAlready
        | Refusal::LastAdmin
        | Refusal::Oneself
        | Refusal::AlreadyThere
        | Refusal::AddressInUse
        | Refusal::NameTaken
        | Refusal::InUse
        | Refusal::NotReady
        | Refusal::NotRead
        | Refusal::Unreadable
        | Refusal::Changed
        | Refusal::Lent
        | Refusal::NotEmpty
        | Refusal::HereAlready
        | Refusal::FilesMissing
        | Refusal::UploadedAlready(_) => StatusCode::CONFLICT,
        Refusal::Wait(_) => StatusCode::TOO_MANY_REQUESTS,
        Refusal::Beyond => StatusCode::RANGE_NOT_SATISFIABLE,
        Refusal::MembersDoNotLead
        | Refusal::NoSuchSource
        | Refusal::NoSuchInstrument
        | Refusal::NoSuchFamily
        | Refusal::NotGrantable
        | Refusal::IntoItself
        | Refusal::Name
        | Refusal::Address
        | Refusal::Rows
        | Refusal::People
        | Refusal::NoPicture
        | Refusal::Look
        | Refusal::Date
        | Refusal::Time
        | Refusal::Venue
        | Refusal::Items
        | Refusal::Markings
        | Refusal::NotAudio
        | Refusal::Step
        | Refusal::NoLibrary
        | Refusal::OtherFormat
        | Refusal::Damaged
        | Refusal::GuestParts
        | Refusal::Loan
        | Refusal::Borrower
        | Refusal::Title
        | Refusal::Difficulty
        | Refusal::Duration
        | Refusal::Label
        | Refusal::Number
        | Refusal::Pages
        | Refusal::Key
        | Refusal::Aliases
        | Refusal::PlaysTwice
        | Refusal::NotPdf(_)
        | Refusal::Accounts(_) => StatusCode::UNPROCESSABLE_ENTITY,
    }
}

/// Runs a change to its end, also when whoever asked closes the connection meanwhile.
pub(crate) async fn to_the_end<T: Send + 'static>(
    change: impl Future<Output = notenwart_service::Result<T>> + Send + 'static,
) -> Answer<T> {
    Ok(tokio::spawn(change).await.map_err(Error::from)??)
}
