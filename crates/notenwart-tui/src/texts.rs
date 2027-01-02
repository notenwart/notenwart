// SPDX-License-Identifier: AGPL-3.0-or-later
//! The texts of the console in English, German and Polish, the English one being the key, as in the web app. The web app's own
//! translations are a TypeScript file outside this crate, which a published crate could not bring along: what both say is
//! said with the same words, and a test compares them.

/// The language of the texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texts {
    English,
    German,
    Polish,
}

impl Texts {
    /// The language the environment asks for (`LC_ALL`, `LC_MESSAGES`, `LANG`); English when unsupported.
    pub fn detect() -> Self {
        let set = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
        Self::of(&["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(set).unwrap_or_default())
    }

    /// Of a locale, `de_DE.UTF-8` or `pl_PL.UTF-8`.
    pub fn of(locale: &str) -> Self {
        let language = locale.split(['_', '-', '.', '@']).next().unwrap_or_default();
        if language.eq_ignore_ascii_case("de") {
            Self::German
        } else if language.eq_ignore_ascii_case("pl") {
            Self::Polish
        } else {
            Self::English
        }
    }

    pub fn get(self, english: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::German => GERMAN.iter().find(|(key, _)| *key == english).map_or(english, |(_, german)| german),
            Self::Polish => POLISH.iter().find(|(key, _)| *key == english).map_or(english, |(_, polish)| polish),
        }
    }

    /// A text with its `{name}`s filled in; what is filled in is not looked at again.
    pub fn fill(self, english: &'static str, values: &[(&str, &str)]) -> String {
        let mut rest = self.get(english);
        let mut text = String::new();
        while let Some((before, after)) = rest.split_once('{') {
            text.push_str(before);
            let (name, after) = after.split_once('}').unwrap_or((after, ""));
            text.push_str(values.iter().find(|(key, _)| *key == name).map_or("", |(_, value)| value));
            rest = after;
        }
        text + rest
    }

    /// `one` or `many` with the number in it, in the form the language has for it.
    pub fn count(self, n: i64, one: &'static str, many: &'static str) -> String {
        // Polish has one for 2–4, 22–24 …, but not 12–14.
        let few = self == Self::Polish && matches!(n % 10, 2..=4) && !matches!(n % 100, 12..=14);
        if let Some((_, text)) = POLISH_FEW.iter().find(|(key, _)| few && *key == many) {
            return text.replace("{n}", &n.to_string());
        }
        self.fill(if n == 1 { one } else { many }, &[("n", &n.to_string())])
    }

    /// What the server refuses, by the code it gives; those of what the console can ask for.
    pub(crate) fn refusal(self, code: &str) -> Option<&'static str> {
        REFUSALS.iter().find(|(one, _)| *one == code).map(|(_, english)| self.get(english))
    }
}

const REFUSALS: &[(&str, &str)] = &[
    ("not_set_up", "The organisation has no library yet."),
    ("not_in_library", "You are not in the library of your organisation."),
    ("needs_admin", "Only admins may do this."),
    ("needs_staff", "Only admins and the library role may do this."),
    ("needs_administrator", "Only an administrator of the organisation may do this."),
    (
        "needs_accounts",
        "This person has signed in before. A new link to choose a password takes the right to manage the accounts of the organisation.",
    ),
    ("has_more_rights", "This account has rights you do not have."),
    ("last_admin", "The library needs an admin: give someone else the role first."),
    ("oneself", "You cannot take yourself out of the library."),
    ("unknown_person", "This person is not in the library any more."),
    ("already_there", "This person is in the library already."),
    ("name", "A name has 1 to 120 characters."),
    ("address", "This is not an email address."),
    ("address_in_use", "This address is in use at this server by somebody else."),
    ("needs_leader", "Only admins, the library staff and leaders may see this."),
    ("unknown_work", "There is no such work any more."),
    ("unknown_ensemble", "There is no such ensemble, or you are not in it."),
];

const GERMAN: &[(&str, &str)] = &[
    // As in the web app.
    ("Overview", "Übersicht"),
    ("People", "Personen"),
    ("Ensembles", "Ensembles"),
    ("Works", "Werke"),
    ("My music", "Meine Noten"),
    ("Admin", "Admin"),
    ("Library staff", "Notenverwaltung"),
    ("Leader", "Leitung"),
    ("Member", "Mitglied"),
    ("Name", "Name"),
    ("Email", "E-Mail"),
    ("Role", "Rolle"),
    ("Composer", "Komponist"),
    ("Arranger", "Arrangeur"),
    ("Lyricist", "Texter"),
    ("Publisher", "Verlag"),
    ("Instrumentation", "Besetzung"),
    ("Place in the archive", "Standort im Archiv"),
    ("Tags", "Schlagwörter"),
    ("Notes", "Notizen"),
    ("Members", "Mitglieder"),
    ("Files", "Dateien"),
    ("Parts", "Stimmen"),
    ("Ensemble", "Ensemble"),
    ("deactivated", "deaktiviert"),
    ("optional", "optional"),
    ("Setting up", "Einrichtung"),
    ("Everything is set up.", "Alles ist eingerichtet."),
    ("{done} of {total} steps done.", "{done} von {total} Schritten erledigt."),
    (
        "People: {people} · Ensembles: {ensembles} · Works: {works} · Parts: {parts} · Recordings: {recordings}",
        "Personen: {people} · Ensembles: {ensembles} · Werke: {works} · Stimmen: {parts} · Aufnahmen: {recordings}",
    ),
    ("Logo", "Logo"),
    ("Check the instruments", "Instrumente prüfen"),
    ("Create the ensembles", "Ensembles anlegen"),
    ("Add people", "Personen hinzufügen"),
    ("Bring in the music", "Noten übernehmen"),
    ("Try a notice", "Einen Hinweis ausprobieren"),
    ("Back up regularly", "Regelmäßig sichern"),
    ("{n} member", "{n} Mitglied"),
    ("{n} members", "{n} Mitglieder"),
    ("{n} work", "{n} Werk"),
    ("{n} works", "{n} Werke"),
    ("{n} part", "{n} Stimme"),
    ("{n} parts", "{n} Stimmen"),
    ("{n} page", "{n} Seite"),
    ("{n} pages", "{n} Seiten"),
    ("No matches", "Keine Treffer"),
    ("No people yet.", "Noch keine Personen."),
    ("No ensembles yet.", "Noch keine Ensembles."),
    ("You are not in an ensemble yet.", "Du bist noch in keinem Ensemble."),
    ("No works yet.", "Noch keine Werke."),
    ("Link to choose a password", "Link zum Festlegen des Passworts"),
    (
        "{name} chooses a password with this link. Give it to them only: whoever has it has the account.",
        "Mit diesem Link legt {name} das Passwort fest. Gib ihn nur dieser Person: Wer ihn hat, hat das Konto.",
    ),
    ("Works once, until {date}.", "Gilt einmal, bis {date}."),
    ("Added. They sign in as before.", "Aufgenommen. Die Anmeldung bleibt wie bisher."),
    ("Remove {name} from the library?", "{name} aus der Bibliothek entfernen?"),
    (
        "They leave all ensembles here. Their account stays with the organisation.",
        "Die Person verlässt hier alle Ensembles. Ihr Konto bleibt bei der Organisation.",
    ),
    (
        "You are not in the library of your organisation. Ask one of its admins to add you.",
        "Du bist nicht in der Bibliothek deiner Organisation. Bitte einen ihrer Admins, dich aufzunehmen.",
    ),
    ("The organisation has no library yet.", "Die Organisation hat noch keine Bibliothek."),
    ("You are not in the library of your organisation.", "Du bist nicht in der Bibliothek deiner Organisation."),
    ("Only admins may do this.", "Das dürfen nur Admins."),
    ("Only admins and the library role may do this.", "Das dürfen nur Admins und die Notenverwaltung."),
    ("Only an administrator of the organisation may do this.", "Das darf nur die Administration der Organisation."),
    (
        "This person has signed in before. A new link to choose a password takes the right to manage the accounts of the organisation.",
        "Diese Person hat sich schon angemeldet. Einen neuen Link für ein Passwort darf nur anlegen, wer die Konten der Organisation verwaltet.",
    ),
    ("This account has rights you do not have.", "Dieses Konto hat Rechte, die du nicht hast."),
    (
        "The library needs an admin: give someone else the role first.",
        "Die Bibliothek braucht einen Admin: Gib die Rolle zuerst jemand anderem.",
    ),
    ("You cannot take yourself out of the library.", "Du kannst dich nicht selbst aus der Bibliothek entfernen."),
    ("This person is not in the library any more.", "Diese Person ist nicht mehr in der Bibliothek."),
    ("This person is in the library already.", "Diese Person ist schon in der Bibliothek."),
    ("A name has 1 to 120 characters.", "Ein Name hat 1 bis 120 Zeichen."),
    ("This is not an email address.", "Das ist keine E-Mail-Adresse."),
    (
        "This address is in use at this server by somebody else.",
        "Diese Adresse ist auf diesem Server schon anders vergeben.",
    ),
    (
        "Only admins, the library staff and leaders may see this.",
        "Das sehen nur Admins, die Notenverwaltung und Leitungen.",
    ),
    ("There is no such work any more.", "Dieses Werk gibt es nicht mehr."),
    ("There is no such ensemble, or you are not in it.", "Dieses Ensemble gibt es nicht, oder du bist nicht darin."),
    // The console's own.
    ("Library", "Bibliothek"),
    ("Server", "Server"),
    ("Signed in as", "Angemeldet als"),
    ("Largest upload", "Größte Datei"),
    ("Reads scans", "Liest Scans"),
    ("AI", "KI"),
    ("yes", "ja"),
    ("no", "nein"),
    ("{name} has the role {role} now.", "{name} hat jetzt die Rolle {role}."),
    ("{name} is not in the library any more.", "{name} ist nicht mehr in der Bibliothek."),
    ("Role of {name}", "Rolle von {name}"),
    ("New person", "Neue Person"),
    ("Working …", "Einen Moment …"),
    ("Search", "Suchen"),
    ("leads", "leitet"),
    // Keys.
    ("search", "Suchen"),
    ("new", "Neu"),
    ("role", "Rolle"),
    ("link", "Link"),
    ("remove", "Entfernen"),
    ("open", "Öffnen"),
    ("back", "Zurück"),
    ("add", "Aufnehmen"),
    ("next field", "Nächstes Feld"),
    ("cancel", "Abbrechen"),
    ("change", "Ändern"),
    ("keep", "Behalten"),
    ("mouse", "Maus"),
    ("mouse off", "Maus aus"),
    ("quit", "Beenden"),
    ("enter", "Enter"),
    ("esc", "Esc"),
    ("tab", "Tab"),
    // Signing in and out.
    ("notenwart tui needs a terminal.", "notenwart tui braucht ein Terminal."),
    ("notenwart tui does not run on Windows yet.", "notenwart tui läuft noch nicht unter Windows."),
    ("notenwart at {server}", "notenwart auf {server}"),
    ("Email: ", "E-Mail: "),
    ("Password (not shown): ", "Passwort (wird nicht angezeigt): "),
    (
        "Code of your authenticator app, or a recovery code (not shown): ",
        "Code deiner Authenticator-App oder ein Wiederherstellungscode (wird nicht angezeigt): ",
    ),
    ("This code is wrong.", "Dieser Code ist falsch."),
    (
        "The address or the password is wrong. An account that has only a passkey or single sign-on signs in to the web app, or chooses a password there first.",
        "Die Adresse oder das Passwort ist falsch. Ein Konto, das nur einen Passkey oder Single Sign-on hat, meldet sich in der Web-App an oder legt dort zuerst ein Passwort fest.",
    ),
    (
        "The second factor of this account is a passkey, and that takes a browser: use {server}/notenwart/, or add an authenticator app to your account there.",
        "Der zweite Faktor dieses Kontos ist ein Passkey, und der braucht einen Browser: Nimm {server}/notenwart/, oder füge deinem Konto dort eine Authenticator-App hinzu.",
    ),
    (
        "Your organisation asks for a second factor, and this account has none yet. Set one up at {server}/notenwart/ first.",
        "Deine Organisation verlangt einen zweiten Faktor, und dieses Konto hat noch keinen. Richte ihn zuerst auf {server}/notenwart/ ein.",
    ),
    (
        "Your session is over. Sign in again to go on.",
        "Deine Sitzung ist zu Ende. Melde dich neu an, um weiterzumachen.",
    ),
    (
        "Signed in again. What you did last may not have been done: do it again.",
        "Wieder angemeldet. Was du zuletzt getan hast, ist vielleicht nicht passiert: Tu es noch einmal.",
    ),
    (
        "Could not sign out: {why} The session ends by itself within eight hours, or in the account settings of the web app.",
        "Abmelden ging nicht: {why} Die Sitzung endet von selbst innerhalb von acht Stunden oder in den Kontoeinstellungen der Web-App.",
    ),
    ("Too many attempts. Try again in {n} minutes.", "Zu viele Versuche. Versuch es in {n} Minuten noch einmal."),
    ("Too many attempts. Try again later.", "Zu viele Versuche. Versuch es später noch einmal."),
    ("This account is deactivated.", "Dieses Konto ist deaktiviert."),
    (
        "“{server}” is no address of a server. It begins with https://; http:// works only for this computer (localhost).",
        "„{server}“ ist keine Adresse eines Servers. Sie beginnt mit https://; http:// geht nur für diesen Rechner (localhost).",
    ),
    (
        "The certificate of {server} cannot be trusted. Nothing was sent.",
        "Dem Zertifikat von {server} ist nicht zu trauen. Es wurde nichts gesendet.",
    ),
    (
        "{server} takes too long to answer. Try again.",
        "{server} braucht zu lange für eine Antwort. Versuch es noch einmal.",
    ),
    (
        "{server} does not answer. Is the address right, and does the server run?",
        "{server} antwortet nicht. Stimmt die Adresse, und läuft der Server?",
    ),
    (
        "At {server} there is no notenwart, or one this program does not fit.",
        "Auf {server} ist kein notenwart oder eines, zu dem dieses Programm nicht passt.",
    ),
    (
        "Something went wrong at the server. Its log says what.",
        "Auf dem Server ist etwas schiefgegangen. Was, steht in seinem Protokoll.",
    ),
];

const POLISH: &[(&str, &str)] = &[
    ("Overview", "Przegląd"),
    ("People", "Osoby"),
    ("Ensembles", "Zespoły"),
    ("Works", "Utwory"),
    ("My music", "Moja muzyka"),
    ("Admin", "Admin"),
    ("Library staff", "Bibliotekarz"),
    ("Leader", "Prowadzący"),
    ("Member", "Członek"),
    ("Name", "Nazwa"),
    ("Email", "Email"),
    ("Role", "Funkcja"),
    ("Composer", "Kompozytor"),
    ("Arranger", "Aranżer"),
    ("Lyricist", "Autor tekstu"),
    ("Publisher", "Wydawca"),
    ("Instrumentation", "Obsada"),
    ("Place in the archive", "Miejsce w archiwum"),
    ("Tags", "Znaczniki"),
    ("Notes", "Uwagi"),
    ("Members", "Członkowie"),
    ("Files", "Pliki"),
    ("Parts", "Głosy"),
    ("Ensemble", "Zespół"),
    ("deactivated", "dezaktywowane"),
    ("optional", "opcjonalne"),
    ("Setting up", "Konfiguracja"),
    ("Everything is set up.", "Wszystko skonfigurowane."),
    ("{done} of {total} steps done.", "Wykonano {done} z {total} kroków."),
    (
        "People: {people} · Ensembles: {ensembles} · Works: {works} · Parts: {parts} · Recordings: {recordings}",
        "Osoby: {people} · Zespoły: {ensembles} · Utwory: {works} · Głosy: {parts} · Nagrania: {recordings}",
    ),
    ("Logo", "Logo"),
    ("Check the instruments", "Sprawdź instrumenty"),
    ("Create the ensembles", "Utwórz zespoły"),
    ("Add people", "Dodaj osoby"),
    ("Bring in the music", "Wprowadź nuty"),
    ("Try a notice", "Wypróbuj powiadomienie"),
    ("Back up regularly", "Regularnie rób kopie zapasowe"),
    ("{n} member", "{n} członek"),
    ("{n} members", "{n} członków"),
    ("{n} work", "{n} utwór"),
    ("{n} works", "{n} utworów"),
    ("{n} part", "{n} głos"),
    ("{n} parts", "{n} głosów"),
    ("{n} page", "{n} strona"),
    ("{n} pages", "{n} stron"),
    ("No matches", "Brak wyników"),
    ("No people yet.", "Jeszcze nie ma osób."),
    ("No ensembles yet.", "Jeszcze nie ma zespołów."),
    ("You are not in an ensemble yet.", "Nie jesteś jeszcze w zespole."),
    ("No works yet.", "Jeszcze nie ma utworów."),
    ("Link to choose a password", "Link do ustawienia hasła"),
    (
        "{name} chooses a password with this link. Give it to them only: whoever has it has the account.",
        "Za pomocą tego linku {name} ustawi hasło. Przekaż go wyłącznie tej osobie: kto go ma, ma dostęp do konta.",
    ),
    ("Works once, until {date}.", "Działa jednorazowo, do {date}."),
    ("Added. They sign in as before.", "Dodano. Loguje się tak jak wcześniej."),
    ("Remove {name} from the library?", "Usunąć osobę {name} z biblioteki?"),
    (
        "They leave all ensembles here. Their account stays with the organisation.",
        "Opuszcza wszystkie zespoły w bibliotece. Jej konto w organizacji pozostaje.",
    ),
    (
        "You are not in the library of your organisation. Ask one of its admins to add you.",
        "Nie należysz do biblioteki swojej organizacji. Poproś jednego z administratorów o dodanie.",
    ),
    ("The organisation has no library yet.", "Organizacja nie ma jeszcze biblioteki."),
    ("You are not in the library of your organisation.", "Nie należysz do biblioteki swojej organizacji."),
    ("Only admins may do this.", "Mogą to robić tylko administratorzy."),
    ("Only admins and the library role may do this.", "Mogą to robić tylko administratorzy i bibliotekarze."),
    ("Only an administrator of the organisation may do this.", "Może to zrobić tylko administrator organizacji."),
    (
        "This person has signed in before. A new link to choose a password takes the right to manage the accounts of the organisation.",
        "Ta osoba już się wcześniej logowała. Wygenerowanie nowego linku do ustawienia hasła wymaga uprawnień do zarządzania kontami organizacji.",
    ),
    ("This account has rights you do not have.", "To konto ma uprawnienia, których nie posiadasz."),
    (
        "The library needs an admin: give someone else the role first.",
        "Biblioteka potrzebuje administratora: najpierw nadaj tę rolę komuś innemu.",
    ),
    ("You cannot take yourself out of the library.", "Nie możesz usunąć siebie z biblioteki."),
    ("This person is not in the library any more.", "Tej osoby nie ma już w bibliotece."),
    ("This person is in the library already.", "Ta osoba jest już w bibliotece."),
    ("A name has 1 to 120 characters.", "Nazwa musi mieć od 1 do 120 znaków."),
    ("This is not an email address.", "To nie jest prawidłowy adres e-mail."),
    (
        "This address is in use at this server by somebody else.",
        "Ten adres jest już używany na tym serwerze przez kogoś innego.",
    ),
    (
        "Only admins, the library staff and leaders may see this.",
        "Mogą to zobaczyć tylko administratorzy, bibliotekarze i prowadzący.",
    ),
    ("There is no such work any more.", "Tego utworu już nie ma."),
    ("There is no such ensemble, or you are not in it.", "Taki zespół nie istnieje albo do niego nie należysz."),
    ("Library", "Biblioteka"),
    ("Server", "Serwer"),
    ("Signed in as", "Zalogowano jako"),
    ("Largest upload", "Największy plik"),
    ("Reads scans", "Czyta skany"),
    ("AI", "AI"),
    ("yes", "tak"),
    ("no", "nie"),
    ("{name} has the role {role} now.", "{name} ma teraz rolę {role}."),
    ("{name} is not in the library any more.", "Osoby {name} nie ma już w bibliotece."),
    ("Role of {name}", "Funkcja: {name}"),
    ("New person", "Nowa osoba"),
    ("Working …", "Przetwarzanie …"),
    ("Search", "Szukaj"),
    ("leads", "prowadzi"),
    ("search", "szukaj"),
    ("new", "nowa"),
    ("role", "rola"),
    ("link", "link"),
    ("remove", "usuń"),
    ("open", "otwórz"),
    ("back", "wstecz"),
    ("add", "dodaj"),
    ("next field", "następne pole"),
    ("cancel", "anuluj"),
    ("change", "zmień"),
    ("keep", "zachowaj"),
    ("mouse", "mysz"),
    ("mouse off", "wyłącz mysz"),
    ("quit", "wyjdź"),
    ("enter", "Enter"),
    ("esc", "Esc"),
    ("tab", "Tab"),
    ("notenwart tui needs a terminal.", "notenwart tui wymaga terminala."),
    ("notenwart tui does not run on Windows yet.", "notenwart tui nie działa jeszcze w systemie Windows."),
    ("notenwart at {server}", "notenwart na {server}"),
    ("Email: ", "Email: "),
    ("Password (not shown): ", "Hasło (niewidoczne): "),
    (
        "Code of your authenticator app, or a recovery code (not shown): ",
        "Kod z aplikacji uwierzytelniającej lub kod zapasowy (niewidoczny): ",
    ),
    ("This code is wrong.", "Ten kod jest nieprawidłowy."),
    (
        "The address or the password is wrong. An account that has only a passkey or single sign-on signs in to the web app, or chooses a password there first.",
        "Nieprawidłowy adres lub hasło. Konto z samym kluczem dostępu lub SSO loguje się przez aplikację webową albo najpierw ustawia tam hasło.",
    ),
    (
        "The second factor of this account is a passkey, and that takes a browser: use {server}/notenwart/, or add an authenticator app to your account there.",
        "Drugim składnikiem tego konta jest klucz dostępu, który wymaga przeglądarki: użyj {server}/notenwart/ albo dodaj tam aplikację uwierzytelniającą.",
    ),
    (
        "Your organisation asks for a second factor, and this account has none yet. Set one up at {server}/notenwart/ first.",
        "Twoja organizacja wymaga uwierzytelniania dwuskładnikowego, a to konto jeszcze go nie ma. Skonfiguruj je najpierw pod {server}/notenwart/.",
    ),
    ("Your session is over. Sign in again to go on.", "Twoja sesja wygasła. Zaloguj się ponownie, aby kontynuować."),
    (
        "Signed in again. What you did last may not have been done: do it again.",
        "Zalogowano ponownie. Ostatnia operacja mogła się nie wykonać — powtórz ją.",
    ),
    (
        "Could not sign out: {why} The session ends by itself within eight hours, or in the account settings of the web app.",
        "Nie udało się wylogować: {why} Sesja wygaśnie samoczynnie w ciągu ośmiu godzin lub w ustawieniach konta w aplikacji webowej.",
    ),
    ("Too many attempts. Try again in {n} minutes.", "Zbyt wiele prób. Spróbuj ponownie za {n} min."),
    ("Too many attempts. Try again later.", "Zbyt wiele prób. Spróbuj ponownie później."),
    ("This account is deactivated.", "To konto jest dezaktywowane."),
    (
        "“{server}” is no address of a server. It begins with https://; http:// works only for this computer (localhost).",
        "„{server}” nie jest adresem serwera. Adres zaczyna się od https://; http:// działa tylko dla tego komputera (localhost).",
    ),
    (
        "The certificate of {server} cannot be trusted. Nothing was sent.",
        "Certyfikat serwera {server} nie jest zaufany. Nic nie zostało wysłane.",
    ),
    ("{server} takes too long to answer. Try again.", "Serwer {server} odpowiada zbyt wolno. Spróbuj ponownie."),
    (
        "{server} does not answer. Is the address right, and does the server run?",
        "Serwer {server} nie odpowiada. Czy adres jest poprawny i czy serwer działa?",
    ),
    (
        "At {server} there is no notenwart, or one this program does not fit.",
        "Pod adresem {server} nie ma instancji notenwart albo jej wersja nie pasuje do tego programu.",
    ),
    (
        "Something went wrong at the server. Its log says what.",
        "Po stronie serwera wystąpił błąd. Szczegóły znajdują się w jego logach.",
    ),
];

/// For a few, by the English plural, where `POLISH` has the form for many; as `plFew` in the web app.
const POLISH_FEW: &[(&str, &str)] =
    &[("{n} works", "{n} utwory"), ("{n} parts", "{n} głosy"), ("{n} pages", "{n} strony")];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_is_the_environments() {
        for (locale, texts) in [
            ("de_AT.UTF-8", Texts::German),
            ("de", Texts::German),
            ("pl_PL.UTF-8", Texts::Polish),
            ("pl", Texts::Polish),
            ("C.UTF-8", Texts::English),
        ] {
            assert_eq!(Texts::of(locale), texts, "{locale}");
        }
        assert_eq!((Texts::of(""), Texts::of("den")), (Texts::English, Texts::English));
    }

    #[test]
    fn what_is_filled_in_stays_as_it_is() {
        let text = Texts::German.fill("{name} has the role {role} now.", &[("name", "{role}"), ("role", "Admin")]);
        assert_eq!(text, "{role} hat jetzt die Rolle Admin.");
        assert_eq!(Texts::English.count(1, "{n} part", "{n} parts"), "1 part");
    }

    #[test]
    fn polish_counts_one_a_few_and_many() {
        let works = |n| Texts::Polish.count(n, "{n} work", "{n} works");
        assert_eq!(works(1), "1 utwór");
        for n in [2, 3, 4, 22, 23, 24, 102] {
            assert_eq!(works(n), format!("{n} utwory"));
        }
        for n in [0, 5, 11, 12, 13, 14, 21, 25, 112] {
            assert_eq!(works(n), format!("{n} utworów"));
        }
        assert_eq!(Texts::Polish.count(3, "{n} member", "{n} members"), "3 członków");
        assert_eq!(Texts::German.count(3, "{n} work", "{n} works"), "3 Werke");
        for (key, _) in POLISH_FEW {
            assert!(POLISH.iter().any(|(known, _)| known == key), "{key}");
        }
    }

    #[test]
    fn all_languages_have_every_text() {
        let names = |text: &str| {
            let mut names: Vec<_> = text.split('{').skip(1).map(|t| t.split('}').next().unwrap().to_owned()).collect();
            names.sort();
            names
        };
        for table in [GERMAN, POLISH] {
            let known = |text: &str| table.iter().any(|(key, _)| *key == text);
            for (_, text) in REFUSALS {
                assert!(known(text), "{text}");
            }
            for (english, translated) in table {
                assert_eq!(names(english), names(translated), "{english}");
                assert_eq!(table.iter().filter(|(key, _)| key == english).count(), 1, "{english}");
            }
        }
        let known =
            |text: &str| GERMAN.iter().any(|(key, _)| *key == text) && POLISH.iter().any(|(key, _)| *key == text);
        // Every English text is somewhere in the code, and with it in the table: `refusal` and `name` go through `get` too.
        let code =
            [include_str!("client.rs"), include_str!("run.rs"), include_str!("draw.rs"), include_str!("console.rs")];
        let code = code.concat()
            + include_str!("run_windows.rs")
            + include_str!("views.rs")
            + include_str!("texts.rs").split("const GERMAN").next().unwrap();
        for (english, _) in GERMAN {
            assert!(code.contains(&format!("\"{english}\"")), "nobody says {english:?}");
        }
        for call in ["texts.get(", "texts.fill(", "texts.count(", ".t(", ".other(", ".at("] {
            for after in code.split(call).skip(1) {
                let Some(text) = after.trim_start().strip_prefix('"').and_then(|text| text.split('"').next()) else {
                    continue;
                };
                assert!(known(text), "not in every language: {text:?}");
            }
        }
    }

    #[test]
    fn it_says_what_the_web_app_says() {
        // Only there in the repository, not in the published crate.
        let web = |path| std::fs::read_to_string(format!("{}/../../web/src/lib/{path}", env!("CARGO_MANIFEST_DIR")));
        let (Ok(german), Ok(polish), Ok(api)) = (web("i18n/de.ts"), web("i18n/pl.ts"), web("api/index.ts")) else {
            return;
        };
        for (key, text) in POLISH_FEW {
            assert!(polish.contains(&format!("'{key}': '{text}'")), "{key}");
        }
        for (file, table) in [(german, GERMAN), (polish, POLISH)] {
            // `'key': 'text',`, the text on the next line if it is long.
            let file = file.replace(":\n\t\t'", ": '");
            let mut compared = 0;
            for (key, text) in table {
                if let Some(line) = file.lines().find_map(|line| line.trim().strip_prefix(&format!("'{key}': '"))) {
                    assert_eq!(line.trim_end_matches(','), format!("{text}'"), "{key}");
                    compared += 1;
                }
            }
            assert!(compared > 60, "{compared}");
        }
        for (code, text) in REFUSALS {
            assert!(api.contains(&format!("\t{code}: '{text}'")), "{code}");
        }
    }
}
