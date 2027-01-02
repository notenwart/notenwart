// SPDX-License-Identifier: AGPL-3.0-or-later
//! No console on Windows yet: kernoid asks for a password without showing it on Unix only.

use crate::Texts;

/// Why the console ended with an error.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Said(String),
}

/// Says that there is none.
pub async fn run(_: &str) -> Result<(), Error> {
    let texts = Texts::detect();
    Err(Error::Said(texts.get("notenwart tui does not run on Windows yet.").into()))
}
