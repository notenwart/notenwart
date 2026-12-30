// SPDX-License-Identifier: AGPL-3.0-or-later
//! What people are told about their ensembles, in the words of a notice: its title and its text.

use crate::{Language, loans::day};

/// How many works a notice names.
const WORKS: usize = 10;

/// Whether Polish counts so many as a few, in the nominative: 2–4, 22–24 …, but not 12–14.
fn polish_few(n: usize) -> bool {
    matches!(n % 10, 2..=4) && !matches!(n % 100, 12..=14)
}

/// New parts for somebody: works by title with the labels of the parts.
pub fn parts(language: Language, ensemble: &str, works: &[(String, Vec<String>)]) -> (String, String) {
    let mut lines: Vec<String> =
        works.iter().take(WORKS).map(|(title, labels)| format!("{title}: {}", labels.join(", "))).collect();
    let more = works.len().saturating_sub(WORKS);
    if more > 0 {
        lines.push(match language {
            Language::English => format!("and {more} more"),
            Language::German => format!("und {more} weitere"),
            Language::Polish => format!("i jeszcze {more}"),
        });
    }
    let title = match (language, works) {
        (Language::English, [(title, _)]) => format!("New music in {ensemble}: {title}"),
        (Language::German, [(title, _)]) => format!("Neue Noten in {ensemble}: {title}"),
        (Language::Polish, [(title, _)]) => format!("Nowe nuty w zespole {ensemble}: {title}"),
        (Language::English, _) => format!("New music in {ensemble}: {} works", works.len()),
        (Language::German, _) => format!("Neue Noten in {ensemble}: {} Werke", works.len()),
        (Language::Polish, _) => {
            let (n, counted) = (works.len(), if polish_few(works.len()) { "utwory" } else { "utworów" });
            format!("Nowe nuty w zespole {ensemble}: {n} {counted}")
        }
    };
    (title, lines.join("\n"))
}

/// A programme that is new or changed.
pub fn programme(
    language: Language,
    ensemble: &str,
    name: &str,
    date: Option<&str>,
    time: Option<&str>,
    venue: Option<&str>,
) -> (String, String) {
    let date = date.map(|date| day(date, language));
    let about: Vec<&str> = [date.as_deref(), time, venue].into_iter().flatten().collect();
    let about = if about.is_empty() { String::new() } else { format!("{}\n", about.join(", ")) };
    match language {
        Language::English => (format!("{ensemble}: {name}"), format!("{about}The programme is new or has changed.")),
        Language::German => (format!("{ensemble}: {name}"), format!("{about}Das Programm ist neu oder geändert.")),
        Language::Polish => (format!("{ensemble}: {name}"), format!("{about}Program jest nowy lub został zmieniony.")),
    }
}

/// Something the leaders wrote on a part.
pub fn markings(language: Language, ensemble: &str, work: &str, part: &str) -> (String, String) {
    match language {
        Language::English => (
            format!("New markings: {work}"),
            format!("The leaders of {ensemble} wrote on “{part}” for everyone who plays it."),
        ),
        Language::German => (
            format!("Neue Eintragungen: {work}"),
            format!("Die Leitung von {ensemble} hat in „{part}“ etwas für alle eingetragen, die das spielen."),
        ),
        Language::Polish => (
            format!("Nowe oznaczenia: {work}"),
            format!("Prowadzący zespołu {ensemble} dodali oznaczenia w głosie „{part}” dla wszystkich grających."),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_work_is_named_and_many_are_counted() {
        let work = |n: usize| (format!("Work {n}"), vec!["Horn 1".to_owned(), "Horn 2".to_owned()]);
        let (title, text) = parts(Language::English, "Band", &[work(1)]);
        assert_eq!((title.as_str(), text.as_str()), ("New music in Band: Work 1", "Work 1: Horn 1, Horn 2"));
        let many: Vec<_> = (1..=12).map(work).collect();
        let (title, text) = parts(Language::German, "Band", &many);
        assert_eq!(title, "Neue Noten in Band: 12 Werke");
        assert_eq!((text.lines().count(), text.lines().last()), (11, Some("und 2 weitere")));
        // Polish counts a few otherwise than many, and 12 to 14 as many.
        for (n, counted) in [(2, "2 utwory"), (4, "4 utwory"), (5, "5 utworów"), (12, "12 utworów"), (22, "22 utwory")]
        {
            let works: Vec<_> = (1..=n).map(work).collect();
            assert_eq!(parts(Language::Polish, "Band", &works).0, format!("Nowe nuty w zespole Band: {counted}"));
        }
    }

    #[test]
    fn a_programme_says_when_and_where_if_it_knows() {
        let said = programme(Language::German, "Band", "Fest", Some("2027-04-25"), Some("19:30"), Some("Halle"));
        assert_eq!(said.0, "Band: Fest");
        assert!(said.1.contains("2027, 19:30, Halle\n"), "{}", said.1);
        assert_eq!(
            programme(Language::English, "Band", "Fest", None, None, None).1,
            "The programme is new or has changed."
        );
    }
}
