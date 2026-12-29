// SPDX-License-Identifier: AGPL-3.0-or-later
//! The instruments a new library starts with, in its language. From then on the catalogue is the library's own.

/// The language of a library: of what notenwart itself writes into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    German,
    Polish,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::English, Self::German, Self::Polish];

    /// As in settings and tables: `en`, `de`, `pl`.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::German => "de",
            Self::Polish => "pl",
        }
    }

    pub fn of_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|language| language.code() == code)
    }
}

/// A family with its instruments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    pub name: &'static str,
    pub instruments: Vec<Instrument>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrument {
    pub name: &'static str,
    /// The key it sounds in, if not C, as the language writes it.
    pub transposition: Option<&'static str>,
    /// Other names, by which it is found in file names and tables.
    pub aliases: Vec<&'static str>,
}

struct BuiltIn {
    family: &'static str,
    english: &'static str,
    german: &'static str,
    polish: &'static str,
    transposition: Option<&'static str>,
    aliases: &'static [&'static str],
}

/// Key, English, German and Polish name.
const FAMILIES: [(&str, &str, &str, &str); 8] = [
    ("woodwind", "Woodwinds", "Holzbläser", "Dęte drewniane"),
    ("brass", "Brass", "Blechbläser", "Dęte blaszane"),
    ("percussion", "Percussion", "Schlagwerk", "Perkusja"),
    ("keyboard", "Keyboards", "Tasteninstrumente", "Klawiszowe"),
    ("strings", "Strings", "Streicher", "Smyczkowe"),
    ("plucked", "Plucked strings", "Zupfinstrumente", "Szarpane"),
    ("voice", "Voices", "Gesang", "Głosy wokalne"),
    ("other", "Other", "Sonstige", "Inne"),
];

#[rustfmt::skip]
const INSTRUMENTS: [BuiltIn; 39] = [
    BuiltIn { family: "woodwind", english: "Piccolo", german: "Piccoloflöte", polish: "Flet piccolo", transposition: None, aliases: &["Pikkolo", "Piccoloflöte", "Picc"] },
    BuiltIn { family: "woodwind", english: "Flute", german: "Flöte", polish: "Flet", transposition: None, aliases: &["Flöte", "Querflöte", "Flet poprzeczny", "Fl"] },
    BuiltIn { family: "woodwind", english: "Recorder", german: "Blockflöte", polish: "Flet prosty", transposition: None, aliases: &["Blockflöte"] },
    BuiltIn { family: "woodwind", english: "Oboe", german: "Oboe", polish: "Obój", transposition: None, aliases: &["Ob"] },
    BuiltIn { family: "woodwind", english: "English horn", german: "Englischhorn", polish: "Rożek angielski", transposition: Some("F"), aliases: &["Englischhorn", "Cor anglais"] },
    BuiltIn { family: "woodwind", english: "Clarinet", german: "Klarinette", polish: "Klarnet", transposition: Some("Bb"), aliases: &["Klarinette", "Clar", "Cl", "Klar"] },
    BuiltIn { family: "woodwind", english: "Eb clarinet", german: "Es-Klarinette", polish: "Klarnet Es", transposition: Some("Eb"), aliases: &["Es-Klarinette"] },
    BuiltIn { family: "woodwind", english: "Bass clarinet", german: "Bassklarinette", polish: "Klarnet basowy", transposition: Some("Bb"), aliases: &["Bassklarinette", "Bass Clar"] },
    BuiltIn { family: "woodwind", english: "Bassoon", german: "Fagott", polish: "Fagot", transposition: None, aliases: &["Fagott", "Bsn", "Fg"] },
    BuiltIn { family: "woodwind", english: "Soprano saxophone", german: "Sopransaxophon", polish: "Saksofon sopranowy", transposition: Some("Bb"), aliases: &["Sopransaxophon", "Sopransax", "Sop Sax"] },
    BuiltIn { family: "woodwind", english: "Alto saxophone", german: "Altsaxophon", polish: "Saksofon altowy", transposition: Some("Eb"), aliases: &["Altsaxophon", "Altsax", "Alto Sax", "A Sax", "Sax altowy"] },
    BuiltIn { family: "woodwind", english: "Tenor saxophone", german: "Tenorsaxophon", polish: "Saksofon tenorowy", transposition: Some("Bb"), aliases: &["Tenorsaxophon", "Tenorsax", "Tenor Sax", "T Sax", "Sax tenorowy"] },
    BuiltIn { family: "woodwind", english: "Baritone saxophone", german: "Baritonsaxophon", polish: "Saksofon barytonowy", transposition: Some("Eb"), aliases: &["Baritonsaxophon", "Baritonsax", "Bari Sax", "Sax barytonowy"] },
    BuiltIn { family: "brass", english: "Horn", german: "Horn", polish: "Waltornia", transposition: Some("F"), aliases: &["Waldhorn", "French horn", "Róg", "Hn", "Hr"] },
    BuiltIn { family: "brass", english: "Trumpet", german: "Trompete", polish: "Trąbka", transposition: Some("Bb"), aliases: &["Trompete", "Tpt", "Trp"] },
    BuiltIn { family: "brass", english: "Flugelhorn", german: "Flügelhorn", polish: "Skrzydłówka", transposition: Some("Bb"), aliases: &["Flügelhorn", "Flgh"] },
    BuiltIn { family: "brass", english: "Cornet", german: "Kornett", polish: "Kornet", transposition: Some("Bb"), aliases: &["Kornett"] },
    BuiltIn { family: "brass", english: "Trombone", german: "Posaune", polish: "Puzon", transposition: None, aliases: &["Posaune", "Pos", "Tbn"] },
    BuiltIn { family: "brass", english: "Bass trombone", german: "Bassposaune", polish: "Puzon basowy", transposition: None, aliases: &["Bassposaune"] },
    BuiltIn { family: "brass", english: "Euphonium", german: "Euphonium", polish: "Eufonium", transposition: None, aliases: &["Bariton", "Baritone", "Baryton", "Sakshorn tenorowy", "Tenorhorn", "Euph"] },
    BuiltIn { family: "brass", english: "Tuba", german: "Tuba", polish: "Tuba", transposition: None, aliases: &["Tb"] },
    BuiltIn { family: "percussion", english: "Timpani", german: "Pauken", polish: "Kotły", transposition: None, aliases: &["Pauken", "Pauke", "Timp"] },
    BuiltIn { family: "percussion", english: "Percussion", german: "Schlagwerk", polish: "Perkusja", transposition: None, aliases: &["Schlagwerk", "Schlagzeug", "Zestaw perkusyjny", "Perc", "Drums", "Drum set"] },
    BuiltIn { family: "percussion", english: "Mallets", german: "Stabspiele", polish: "Instrumenty sztabkowe", transposition: None, aliases: &["Stabspiele", "Glockenspiel", "Dzwonki", "Xylophon", "Xylophone", "Ksylofon", "Vibraphon", "Wibrafon", "Marimba"] },
    BuiltIn { family: "keyboard", english: "Piano", german: "Klavier", polish: "Fortepian", transposition: None, aliases: &["Klavier", "Pianino", "Pno", "Pf"] },
    BuiltIn { family: "keyboard", english: "Organ", german: "Orgel", polish: "Organy", transposition: None, aliases: &["Orgel"] },
    BuiltIn { family: "keyboard", english: "Keyboard", german: "Keyboard", polish: "Keyboard", transposition: None, aliases: &["Keys", "Synthesizer", "Syntezator"] },
    BuiltIn { family: "strings", english: "Violin", german: "Violine", polish: "Skrzypce", transposition: None, aliases: &["Violine", "Geige", "Vl", "Vn"] },
    BuiltIn { family: "strings", english: "Viola", german: "Bratsche", polish: "Altówka", transposition: None, aliases: &["Bratsche", "Va"] },
    BuiltIn { family: "strings", english: "Cello", german: "Violoncello", polish: "Wiolonczela", transposition: None, aliases: &["Violoncello", "Vc"] },
    BuiltIn { family: "strings", english: "Double bass", german: "Kontrabass", polish: "Kontrabas", transposition: None, aliases: &["Kontrabass", "Bass", "Kb", "Cb"] },
    BuiltIn { family: "plucked", english: "Guitar", german: "Gitarre", polish: "Gitara", transposition: None, aliases: &["Gitarre", "Git", "Gtr"] },
    BuiltIn { family: "plucked", english: "Electric bass", german: "E-Bass", polish: "Gitara basowa", transposition: None, aliases: &["E-Bass", "Bass guitar", "Bassgitarre", "Bas elektryczny"] },
    BuiltIn { family: "plucked", english: "Harp", german: "Harfe", polish: "Harfa", transposition: None, aliases: &["Harfe"] },
    BuiltIn { family: "plucked", english: "Ukulele", german: "Ukulele", polish: "Ukulele", transposition: None, aliases: &["Uke"] },
    BuiltIn { family: "voice", english: "Soprano", german: "Sopran", polish: "Sopran", transposition: None, aliases: &["Sopran"] },
    BuiltIn { family: "voice", english: "Alto", german: "Alt", polish: "Alt", transposition: None, aliases: &["Alt"] },
    BuiltIn { family: "voice", english: "Tenor", german: "Tenor", polish: "Tenor", transposition: None, aliases: &[] },
    BuiltIn { family: "voice", english: "Bass voice", german: "Bass (Gesang)", polish: "Bas (śpiew)", transposition: None, aliases: &["Bass (Chor)", "Bariton (Chor)", "Bas (chór)", "Baryton (chór)"] },
];

/// The built-in catalogue. The names in the other languages stay as aliases, so that files and tables in them are understood.
pub fn built_in(language: Language) -> Vec<Family> {
    let family = |(key, english, german, polish): (&'static str, &'static str, &'static str, &'static str)| {
        let of = INSTRUMENTS.iter().filter(|instrument| instrument.family == key);
        let name = match language {
            Language::English => english,
            Language::German => german,
            Language::Polish => polish,
        };
        Family { name, instruments: of.map(|instrument| instrument.named(language)).collect() }
    };
    FAMILIES.into_iter().map(family).collect()
}

impl BuiltIn {
    fn named(&self, language: Language) -> Instrument {
        let (name, others) = match language {
            Language::English => (self.english, [self.german, self.polish]),
            Language::German => (self.german, [self.english, self.polish]),
            Language::Polish => (self.polish, [self.english, self.german]),
        };
        let mut aliases: Vec<&str> = Vec::new();
        for alias in others.into_iter().chain(self.aliases.iter().copied()) {
            let known = |known: &str| known.to_lowercase() == alias.to_lowercase();
            if !known(name) && !aliases.iter().any(|alias| known(alias)) {
                aliases.push(alias);
            }
        }
        // German and Polish write B and Es for B flat and E flat.
        let transposition = match (language, self.transposition) {
            (Language::German | Language::Polish, Some("Bb")) => Some("B"),
            (Language::German | Language::Polish, Some("Eb")) => Some("Es"),
            (_, key) => key,
        };
        Instrument { name, transposition, aliases }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn find(language: Language, name: &str) -> Instrument {
        let mut all = built_in(language).into_iter().flat_map(|family| family.instruments);
        all.find(|instrument| instrument.name == name).unwrap()
    }

    #[test]
    fn named_in_the_language_and_found_in_the_other() {
        let clarinet = find(Language::German, "Klarinette");
        assert_eq!(clarinet.transposition, Some("B"));
        assert!(clarinet.aliases.contains(&"Clarinet") && !clarinet.aliases.contains(&"Klarinette"));
        let trumpet = find(Language::English, "Trumpet");
        assert_eq!((trumpet.transposition, trumpet.aliases[0]), (Some("Bb"), "Trompete"));
        let pl_trumpet = find(Language::Polish, "Trąbka");
        assert_eq!(pl_trumpet.transposition, Some("B"));
        assert!(pl_trumpet.aliases.contains(&"Trumpet") && pl_trumpet.aliases.contains(&"Trompete"));
    }

    #[test]
    fn complete_and_without_duplicates() {
        for language in Language::ALL {
            let families = built_in(language);
            assert_eq!(families.iter().map(|family| family.instruments.len()).sum::<usize>(), INSTRUMENTS.len());
            let names: BTreeSet<_> =
                families.iter().flat_map(|f| &f.instruments).map(|i| i.name.to_lowercase()).collect();
            assert_eq!(names.len(), INSTRUMENTS.len());
            assert_eq!(Language::of_code(language.code()), Some(language));
        }
    }
}
