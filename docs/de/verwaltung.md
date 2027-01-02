---
title: Verwaltung
parent: Deutsch
nav_order: 5
permalink: /de/verwaltung/
lang: de
---

# Verwaltung

Admins richten die Bibliothek ein, nehmen Personen auf und geben ihnen ihre Rollen. Wie ein Server installiert wird, steht auf
Englisch unter [Running a server]({{ '/operations/' | relative_url }}).

## Der erste Start

Wer den Server betreibt, gibt der ersten Administratorin oder dem ersten Administrator einen Link, um ein Passwort zu wählen. Nach
der Anmeldung heißt es *Bibliothek einrichten*: ihr Name und die Sprache der mitgebrachten Instrumente. Wer das tut, ist ihr
erster Admin.

## Einrichtung

*System*, für Admins, listet die Schritte und welche erledigt sind; *Meine Noten* erinnert Admins an offene.

1. **Logo** (optional) – unter *Einstellungen*. Es steht oben auf jeder Seite.
2. **Instrumente prüfen** – siehe [Instrumente]({{ '/de/notenverwaltung/' | relative_url }}#instrumente); hak es selbst ab.
3. **Ensembles anlegen** – Chöre, Orchester, Klassen, Kurse.
4. **Personen hinzufügen** – siehe unten.
5. **Noten übernehmen** – siehe [Einen Ordner importieren]({{ '/de/notenverwaltung/' | relative_url }}#einen-ordner-importieren).
6. **E-Mail** – für Hinweise per E-Mail; das richtet der Betreiber auf dem Server ein.
7. **Einen Hinweis ausprobieren** – schickt dir selbst einen.
8. **Regelmäßig sichern** – macht der Betreiber; hak es ab, wenn es läuft *und* eine Sicherung zur Probe zurückgespielt wurde.

Darunter steht bei *Dieser Server* die Version, ob E-Mails verschickt werden, wie groß eine Datei sein darf und was in der
Bibliothek ist.

![Die Seite System mit den Schritten der Einrichtung]({{ '/assets/screenshots/system-de.png' | relative_url }})

**Eine Bibliothek von einem einzelnen Rechner:** Wer mit notenwart auf dem
[eigenen Rechner]({{ '/de/eigener-rechner/' | relative_url }}) angefangen hat, gibt dir die exportierte Datei; *Einstellungen* →
*Bibliothek importieren* liest sie ein, solange es hier noch keine Werke und Ensembles gibt.

**Bilder von Personen:** Unter *Einstellungen* entscheidest du, ob Leitungen und die Notenverwaltung die Bilder sehen, die Personen
für ihr Konto gewählt haben. Denk darüber nach, wenn viele minderjährig sind.

## Personen

*Personen* listet alle in der Bibliothek mit Rolle und Ensembles.

**Eine Person:** Name, E-Mail, Rolle, *Hinzufügen*. Gibt es für die Adresse noch kein Konto, wird eines angelegt, und du bekommst
einen Link, mit dem die Person ihr Passwort wählt. Gib ihn nur ihr: Wer ihn hat, hat das Konto. Er gilt einmal und einen Tag lang;
das Link-Symbol in der Zeile macht einen neuen. notenwart verschickt dafür keine E-Mail.

**Viele auf einmal:** *Aus einer Tabelle importieren* nimmt eine CSV-Datei aus Excel, LibreOffice oder Numbers mit den Spalten Name
und E-Mail und, wenn du willst, Rolle, Ensemble, Instrument und Stimme, deutsch, englisch oder polnisch; *Vorlage herunterladen* hat sie. Eine
Zeile je Person und Ensemble, höchstens 2000. Erst wird jede Zeile geprüft, und importiert wird nur, wenn alle stimmen. Fehlende
Ensembles werden angelegt. Die Links kommen als Datei – nur dann, also speichere sie.

**Mehrere in der Tabelle:** Kreuze sie an, um sie in ein Ensemble aufzunehmen, mit einem Instrument, oder daraus zu entfernen, ihre
Rolle zu ändern, neue Links zu machen oder sie zu entfernen.

**Rollen** erklärt die [Übersicht]({{ '/de/' | relative_url }}). Niemand nimmt sich selbst die Rolle Admin oder entfernt sich
selbst: Die Bibliothek hat immer einen Admin.

**Nach einem Schuljahr:** *Mitglieder ohne Ensemble auswählen* kreuzt die an, die ausgeschieden sind, um sie durchzusehen und zu
entfernen.

## Konten

Wer aus der Bibliothek entfernt wird, verlässt ihre Ensembles, behält aber das Konto: Das gehört zur Organisation. **Die
Administration der Organisation** verwaltet Konten unter `/app/` – wer den Server als Erstes eingerichtet hat, gehört dazu. Sie

- macht einen neuen Link für jemanden, der das Passwort vergessen hat,
- deaktiviert und löscht Konten,
- beantwortet Anträge zu persönlichen Daten.

Ein Admin der Bibliothek, der nicht zur Administration gehört, legt Konten für neue Personen an und macht neue Links für die, die
sich noch nicht angemeldet haben; mehr nicht.

## Persönliche Daten

- Eine Kopie der eigenen Daten bekommen oder ihre Löschung verlangen kann jede Person in ihrem Konto unter *Datenschutz*. Für
  andere macht es die Administration der Organisation. Beide Links stehen auf der Seite *System*.
- Ein Antrag auf Löschung wird abgelehnt, solange die Person gedruckte Noten ausgeliehen hat oder der einzige Admin der Bibliothek
  ist. Wer als Administration ein deaktiviertes Konto löscht, wird dadurch **nicht** aufgehalten – sieh vorher nach.
- notenwart speichert Namen, E-Mail-Adressen, Rollen, Ensembles, Instrumente, Ausleihen und was Personen in ihre Noten schreiben. Es
  gibt kein Tracking und keine Telemetrie.

Wer einen Server betreibt, ist für die Daten darauf verantwortlich und für die Rechte an den Noten, die dort geteilt werden.
