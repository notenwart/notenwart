// SPDX-License-Identifier: AGPL-3.0-or-later
//! Links for people without an account, a substitute for a concert: chosen parts of an ensemble until a day.

use uuid::Uuid;

use crate::{Language, NAME, loans::day, programmes::is_date, works::text};

/// The most parts of one link.
const PARTS: usize = 200;
/// How many days ahead a link may work.
pub const DAYS: i32 = 366;

/// A link as somebody makes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    /// Whom it is for.
    pub name: String,
    pub parts: Vec<Uuid>,
    /// The last day it works, as `2027-04-25`.
    pub expires_on: String,
}

/// What is wrong with what was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    Name,
    Parts,
    Date,
}

impl Details {
    pub fn clean(mut self) -> Result<Self, Wrong> {
        let name = text(Some(self.name)).filter(|name| name.chars().count() <= NAME).ok_or(Wrong::Name)?;
        self.parts.sort_unstable();
        self.parts.dedup();
        if !(1..=PARTS).contains(&self.parts.len()) {
            return Err(Wrong::Parts);
        }
        if !is_date(&self.expires_on) {
            return Err(Wrong::Date);
        }
        Ok(Self { name, ..self })
    }
}

/// The title and the text that tell whoever made a link that it ends.
pub fn ending(language: Language, name: &str, expires_on: &str) -> (String, String) {
    let day = day(expires_on, language);
    match language {
        Language::English => (
            format!("The guest link for {name} ends"),
            format!("It works until the end of {day}. If it is needed for longer, make a new one."),
        ),
        Language::German => (
            format!("Der Gastlink für {name} endet"),
            format!("Er gilt bis zum Ende des {day}. Wird er länger gebraucht, ist ein neuer nötig."),
        ),
        Language::Polish => (
            format!("Link dla gościa ({name}) wygasa"),
            format!("Działa do końca dnia {day}. Jeśli jest potrzebny dłużej, utwórz nowy."),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_someone_parts_and_a_day() {
        let part = Uuid::from_u128(1);
        let link = Details { name: " Max ".into(), parts: vec![part, part], expires_on: "2027-04-25".into() };
        let clean = link.clone().clean().unwrap();
        assert_eq!((clean.name.as_str(), clean.parts.len()), ("Max", 1));
        assert_eq!(Details { name: " ".into(), ..link.clone() }.clean(), Err(Wrong::Name));
        assert_eq!(Details { parts: vec![], ..link.clone() }.clean(), Err(Wrong::Parts));
        assert_eq!(
            Details { parts: (0..201).map(Uuid::from_u128).collect(), ..link.clone() }.clean(),
            Err(Wrong::Parts)
        );
        assert_eq!(Details { expires_on: "soon".into(), ..link }.clean(), Err(Wrong::Date));
    }
}
