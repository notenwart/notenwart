---
title: Im Terminal
parent: Deutsch
nav_order: 6
permalink: /de/terminal/
lang: de
---

# Im Terminal

`notenwart tui` zeigt die Bibliothek im Terminal, für schnelle Arbeiten auf einem Server ohne Browser oder vom eigenen Rechner aus:

- **Übersicht**: wer du bist und, für Admins, was der Server kann, was in der Bibliothek ist und die Schritte der Einrichtung
- **Personen**: suchen; Admins nehmen Personen auf, ändern ihre Rolle, erstellen einen neuen Link für das Passwort und entfernen sie
- **Ensembles**: ihre Mitglieder mit dem, was sie spielen, und ihre Werke
- **Werke**: suchen, Angaben, Dateien und Stimmen – oder, für Mitglieder, **Meine Noten** mit den eigenen Stimmen

Es gelten die Rechte deines Kontos, wie in der Web-App: Was du nicht darfst, wird nicht angeboten. Noten selbst zeigt es nicht, und
alles andere – Hochladen, Aufteilen, Programme, Ausleihe – ist in der Web-App.

## Starten

```sh
notenwart tui --server https://music.example.org
```

Es ist dasselbe Programm, das den Server betreibt; es braucht nur die Adresse und geht deshalb von jedem Rechner mit macOS oder
Linux aus. Neben dem Server kann `--server` wegbleiben: Die Adresse steht in den Einstellungen. Im Container, der dazu
seine öffentliche Adresse selbst erreichen muss, oder mit dem Image anderswo:

```sh
docker compose exec -e LANG=de_DE.UTF-8 notenwart notenwart tui
docker run --rm -it -e LANG=de_DE.UTF-8 ghcr.io/notenwart/notenwart:0.2.1 tui --server https://music.example.org
```

Es fragt nach deiner E-Mail-Adresse und deinem Passwort und, falls dein Konto das hat, nach einem Code deiner Authenticator-App oder
einem Wiederherstellungscode. Passwort und Code werden nicht angezeigt und nicht aufbewahrt, und beim Beenden wirst du abgemeldet.
Ein Konto, das **nur einen Passkey oder Single Sign-on** hat, kann sich hier nicht anmelden: Nimm die Web-App, oder lege in deinem
Konto zuerst ein Passwort fest. Ist dein zweiter Faktor ein Passkey, füge eine Authenticator-App hinzu.

Ein Passwort geht nur über HTTPS hinaus; `http://` geht für einen Server auf demselben Rechner.

## Tasten und Maus

Unten stehen die Tasten, die gerade etwas tun. Ein Klick tut, was die Taste oder die Zeile darunter tut, ein zweiter Klick auf eine
Zeile öffnet sie.

| Taste | Macht |
|---|---|
| `1` … `4`, Tab | wechselt den Bereich und fragt den Server neu |
| ↑ ↓, Bild auf, Bild ab, Pos1, Ende | bewegt sich in einer Liste oder Seite |
| Enter, Esc | öffnet, geht zurück |
| `/` | sucht |
| `n`, `r`, `l`, `d` | neue Person, ihre Rolle, ein Link zum Festlegen des Passworts, aus der Bibliothek entfernen |
| `m` | gibt die Maus ans Terminal zurück, um einen Link zu markieren und zu kopieren; noch einmal holt sie wieder |
| `q`, Strg+C | beendet |

Niemand wird ohne eine Rückfrage mit Namen entfernt.

Es spricht Deutsch oder Polnisch, wenn das Terminal es tut (`LANG=de_DE.UTF-8`, `LANG=pl_PL.UTF-8`), sonst Englisch. `NO_COLOR=1` schaltet die Farben ab.
