// SPDX-License-Identifier: AGPL-3.0-or-later
//! The terminal interface of notenwart (`notenwart tui`): the overview with the steps of setting up, people (search, add, role,
//! link to choose a password, remove), ensembles (members, works) and works (search, files, parts) – or, for a member,
//! the music they play. Music itself is not shown.
//!
//! It is a client of the HTTP API like the web app, so it works beside the running server and from another computer, and
//! whoever signs in has the rights of their account and is not offered more. Everything goes with the keyboard and with
//! the mouse: a click does what the key or the row under it does, the wheel what the arrow keys do; `m` hands the mouse
//! back to the terminal, to select a link, say.
//!
//! [`Console`] is the state, without a terminal and without a server; [`draw`] draws it; a [`Session`] carries out what it
//! asks for; [`run`] puts them together.

mod clean;
mod client;
mod console;
mod draw;
#[cfg_attr(windows, path = "run_windows.rs")]
mod run;
mod texts;
mod theme;
mod views;

pub use client::{Client, Failure, Next, Session};
pub use console::{Areas, Console, Input, Outcome, Page, Request, Tab};
pub use draw::draw;
pub use run::{Error, run};
pub use texts::Texts;
pub use theme::Theme;
pub use views::*;

#[cfg(test)]
mod tests;
