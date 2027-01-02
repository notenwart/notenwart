---
title: Auf dem eigenen Rechner
parent: Deutsch
nav_order: 7
permalink: /de/eigener-rechner/
lang: de
---

# Auf dem eigenen Rechner

notenwart läuft auch ohne Server: als Bibliothek auf deinem eigenen Rechner, nur für dich. Es gibt kein Konto und keine Anmeldung,
und es braucht kein Docker, kein PostgreSQL und keine Einstellungen. Werke, Stimmen, Ensembles, Programme, Aufnahmen, Ausleihen und
Eintragungen sind wie auf einem Server. Was andere Menschen braucht, fehlt: Personen aufnehmen, Gastzugänge, Hinweise.

## Starten

Zu jeder [Version](https://github.com/notenwart/notenwart/releases/latest) gibt es das Programm als Paket: für Macs mit
Apple-Chip (`aarch64-apple-darwin`), für Windows (`x86_64-pc-windows-msvc`) und für Linux (`x86_64` und `aarch64`). Entpacke es, öffne
ein Terminal in dem Ordner und starte es:

```sh
./notenwart local
```

Die Pakete sind noch nicht von Apple oder Microsoft signiert; deshalb warnen Mac und Windows beim ersten Start vor dem Programm oder
lehnen es ab. Woher es stammt, lässt sich mit GitHubs `gh` prüfen: `gh attestation verify <Paket> --repo notenwart/notenwart`. Mit
[Rust](https://rustup.rs) und CMake lässt sich das Programm auch selbst bauen: `cargo install --locked notenwart`.

Es zeigt einen **Link**. Öffne ihn in einem Browser auf demselben Rechner; er gilt einmal und zehn Minuten lang, und die
Eingabetaste zeigt einen neuen. Gib der Bibliothek dann einen Namen und wähle die Sprache ihrer Instrumente. *Strg+C* beendet das
Programm, und beim nächsten Start gibt es einen neuen Link.

| Option | Wofür |
|---|---|
| `--dir` | ein anderer Ordner für die Bibliothek; jeder ist eine eigene Bibliothek |
| `--port` | ein anderer Port als 8049. Auf dem Gerät behaltene Stimmen und Einstellungen im Browser gehören zum Port |
| `--name` | dein Name in der Bibliothek |
| `--key-file` | bewahrt den Schlüssel in dieser Datei auf statt im Schlüsselspeicher des Systems, etwa auf einem Linux ohne einen |

## Wo die Noten liegen

In einem Ordner auf diesem Rechner, den das Programm beim Start nennt. Alles darin ist verschlüsselt; der Schlüssel liegt im
Schlüsselspeicher des Systems (auf dem Mac im Schlüsselbund). Antwort bekommt nur dieser Rechner, und dort nur ein Browser, der mit
dem Link geöffnet wurde.

**Ohne den Schlüssel kann niemand den Ordner öffnen.** Eine Kopie des Ordners allein ist deshalb keine Sicherung: Exportiere die
Bibliothek.

Muss ein neueres notenwart seine Tabellen umstellen, legt es vorher im Ordner `copies` eine Kopie davon ab, verschlüsselt wie das
Original; die neuesten drei bleiben. Reicht der Platz dafür nicht, ändert es nichts und sagt es. Die Kopien sind für den Fall, dass
bei einem Update etwas schiefgeht, und enthalten weder PDFs noch Aufnahmen.

## Sichern und umziehen

*Einstellungen* → *Bibliothek exportieren* gibt dir alles in einer Datei, die auf `.notenwart` endet. Innen ist sie ein ZIP, mit den
PDFs und Aufnahmen, wie sie sind. **Die Datei ist nicht verschlüsselt**: Bewahre sie dort auf, wo sonst niemand herankommt.

*Einstellungen* → *Bibliothek importieren* liest eine solche Datei ein, in eine neue Bibliothek auf einem anderen Rechner ebenso wie
auf dem Server deines Ensembles oder deiner Schule. Auf einem Server machen das Admins. Die Bibliothek dort darf noch keine Werke
oder Ensembles haben; ihre Instrumente werden durch die der Datei ersetzt. Bevor sich etwas ändert, siehst du, wie viel in der Datei
ist. Bricht der Import ab, wähle die Datei noch einmal: Was schon da ist, wird nicht ein zweites Mal gesendet.

Danach gibt es **zwei Bibliotheken, die nichts voneinander wissen**. Arbeite mit einer weiter. An beiden Orten muss dieselbe Version
von notenwart laufen, sonst weist der Import darauf hin.

Auf dem Server bist du Mitglied der Ensembles, in denen du warst, und was du dir selbst ausgeliehen hast, bleibt dir zugeordnet.
Ausleihen an andere behalten den Namen, den du eingetragen hast. Danach
[nimmst du die Personen auf]({{ '/de/verwaltung/' | relative_url }}#personen).
