// SPDX-License-Identifier: AGPL-3.0-or-later
//! Printed parts lent from the archive, and how someone is told to bring them back.

use uuid::Uuid;

use crate::{
    Language, NAME,
    programmes::is_date,
    works::{label, text},
};

/// The most copies in one loan.
const COPIES: i32 = 999;
/// The longest note, in characters.
const NOTE: usize = 300;

/// What is written about a loan. Whoever changes one sends all of it: what is missing is cleared.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    /// As on the paper: "Trompete 2", "complete set".
    pub item: String,
    pub quantity: i32,
    /// The account of whoever borrows it.
    pub borrower: Option<Uuid>,
    /// The name of someone without an account.
    pub borrower_name: Option<String>,
    /// Days as `2027-04-25`. Today, if it is not said.
    pub lent_on: Option<String>,
    pub due_on: Option<String>,
    pub returned_on: Option<String>,
    pub note: Option<String>,
}

/// What is wrong with what was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    Item,
    Borrower,
    Date,
}

impl Details {
    pub fn clean(self) -> Result<Self, Wrong> {
        let item = label(&self.item).map_err(|_| Wrong::Item)?;
        let note = text(self.note);
        if !(1..=COPIES).contains(&self.quantity) || note.as_ref().is_some_and(|note| note.chars().count() > NOTE) {
            return Err(Wrong::Item);
        }
        let borrower_name = text(self.borrower_name).filter(|_| self.borrower.is_none());
        let is_named = borrower_name.as_ref().is_some_and(|name| name.chars().count() <= NAME);
        if self.borrower.is_none() && !is_named {
            return Err(Wrong::Borrower);
        }
        let [lent_on, due_on, returned_on] = [self.lent_on, self.due_on, self.returned_on].map(text);
        if ![&lent_on, &due_on, &returned_on].into_iter().flatten().all(|day| is_date(day)) {
            return Err(Wrong::Date);
        }
        Ok(Self { item, borrower_name, lent_on, due_on, returned_on, note, ..self })
    }
}

/// The title and the text that ask someone to bring back what they borrowed.
pub fn reminder(language: Language, work: &str, item: &str, due_on: &str, overdue: bool) -> (String, String) {
    let day = day(due_on, language);
    match (language, overdue) {
        (Language::English, false) => {
            (format!("Please return by {day}: {work}"), format!("You borrowed “{item}” of “{work}” from the archive."))
        }
        (Language::English, true) => {
            (format!("Overdue: {work}"), format!("“{item}” of “{work}” was to be back by {day}. Please return it."))
        }
        (Language::German, false) => {
            (format!("Bitte bis {day} zurückgeben: {work}"), format!("Aus dem Archiv geliehen: „{item}“ von „{work}“."))
        }
        (Language::German, true) => {
            (format!("Überfällig: {work}"), format!("„{item}“ von „{work}“ war bis {day} geliehen. Bitte zurückgeben."))
        }
        (Language::Polish, false) => (
            format!("Proszę zwrócić do {day}: {work}"),
            format!("Wypożyczono z archiwum: „{item}” z utworu „{work}”."),
        ),
        (Language::Polish, true) => (
            format!("Po terminie: {work}"),
            format!("„{item}” z utworu „{work}” miało zostać zwrócone do {day}. Proszę o zwrot."),
        ),
    }
}

/// A day as `2027-04-05`, as people write it.
pub(crate) fn day(written: &str, language: Language) -> String {
    const MONTHS_EN: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const MONTHS_PL: [&str; 12] = [
        "stycznia",
        "lutego",
        "marca",
        "kwietnia",
        "maja",
        "czerwca",
        "lipca",
        "sierpnia",
        "września",
        "października",
        "listopada",
        "grudnia",
    ];
    let numbers: Vec<usize> = written.split('-').filter_map(|part| part.parse().ok()).collect();
    let [year, month @ 1..=12, day] = numbers[..] else { return written.to_owned() };
    match language {
        Language::English => format!("{day} {} {year}", MONTHS_EN[month - 1]),
        Language::German => format!("{day}.{month}.{year}"),
        Language::Polish => format!("{day} {} {year}", MONTHS_PL[month - 1]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loan() -> Details {
        let name = Some(" Karl ".to_owned());
        Details { item: " Horn 1 ".into(), quantity: 2, borrower_name: name, ..Details::default() }
    }

    #[test]
    fn a_loan_says_what_and_to_whom() {
        let clean = loan().clean().unwrap();
        assert_eq!((clean.item.as_str(), clean.borrower_name.as_deref()), ("Horn 1", Some("Karl")));
        // The name of an account is the account's.
        let to_account = Details { borrower: Some(Uuid::nil()), ..loan() }.clean().unwrap();
        assert_eq!(to_account.borrower_name, None);
        for (wrong, why) in [
            (Details { item: " ".into(), ..loan() }, Wrong::Item),
            (Details { quantity: 0, ..loan() }, Wrong::Item),
            (Details { note: Some("n".repeat(301)), ..loan() }, Wrong::Item),
            (Details { borrower_name: Some(" ".into()), ..loan() }, Wrong::Borrower),
            (Details { due_on: Some("2027-02-29".into()), ..loan() }, Wrong::Date),
        ] {
            assert_eq!(wrong.clean(), Err(why));
        }
    }

    #[test]
    fn a_reminder_names_the_day_as_people_do() {
        let (title, _) = reminder(Language::German, "Marsch", "Horn 1", "2027-04-05", false);
        assert_eq!(title, "Bitte bis 5.4.2027 zurückgeben: Marsch");
        let (_, text) = reminder(Language::English, "March", "Horn 1", "2027-04-05", true);
        assert_eq!(text, "“Horn 1” of “March” was to be back by 5 April 2027. Please return it.");
        let (title, _) = reminder(Language::Polish, "Marsz", "Waltornia 1", "2027-04-05", false);
        assert_eq!(title, "Proszę zwrócić do 5 kwietnia 2027: Marsz");
    }
}
