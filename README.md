<p align="center">
  <picture>
    <source srcset="docs/assets/notenwart-lockup-on-dark.svg" media="(prefers-color-scheme: dark)">
    <img src="docs/assets/notenwart-lockup-on-light.svg" alt="notenwart" width="420">
  </picture>
</p>

# notenwart

Self-hosted sheet music library for choirs, orchestras, bands and music schools.

PDFs are uploaded, split into parts and given to ensembles; everyone sees the parts they play – on a phone, a tablet or the
music stand, also without a connection. With programmes, markings, recordings to practise with, loans of printed parts and guest
links for substitutes. The web app speaks English, German and Polish, and so does a
small interface for the terminal, `notenwart tui`.

![My music: an ensemble with a programme and the parts of one member](docs/assets/screenshots/my-music-en.png)

> **Status: early.** Since 0.2.0 notenwart stands on [kernoid](https://github.com/kernoid/kernoid) (accounts, sign-in) and
> [aktujo](https://github.com/aktujo/aktujo) (documents), other than 0.1.0, whose data cannot be taken over. Until 1.0 every
> minor version may change the API and the settings.

A project of [falkOSS](https://falkoss.org).

## Running it

**For yourself, on your own computer** – no server, no database, no account ([guide](docs/guide/local.md)):
unpack the package of the [latest release](https://github.com/notenwart/notenwart/releases/latest) for macOS, Windows or Linux, and in it:

```sh
./notenwart local
```

**For an ensemble or a school**, on a server with Docker, in the folder [`deploy/`](deploy/):

```sh
cp env.example .env             # fill in every value; it says how
docker compose run --rm notenwart set-up --organisation "Town Band" --administrator anna@example.org --name Anna
docker compose up -d
```

`set-up` prints a link where the administrator chooses a password. HTTPS, backups, restoring and running it without
containers are in [Running a server](docs/operations.md), the settings in [Configuration](docs/configuration.md); how to use it in
the [user guide](docs/guide/index.md), [auf Deutsch](docs/de/index.md). To build it: [Contributing](docs/contributing.md).

## What is where

| Path | What |
|---|---|
| `crates/notenwart-core/` | The domain without I/O: roles, built-in instruments, the import of people, works and parts, PDF pages |
| `crates/notenwart-store/` | notenwart's own tables, in PostgreSQL or SQLite, and every SQL query on them |
| `crates/notenwart-service/` | Every command and query, with the caller's role checked |
| `crates/notenwart-api/` | The HTTP API under `/notenwart/api/v1` |
| `crates/notenwart-web/` | The built web app, in the binary |
| `crates/notenwart-tui/` | The terminal interface, a client of the API |
| `crates/notenwart/` | The program: `serve`, `local`, `set-up`, `tui`, `healthcheck`, `openapi`, `licenses` |
| `web/` | The web app's source (Vite, Svelte 5, TypeScript) |
| `api/openapi.json` | The description of the API, written by `notenwart openapi` – **MIT-licensed**, the base for every client |
| `deploy/` | Docker Compose, settings to start from, backup and restore |
| `docs/` | The documentation: user guide in English, German and Polish, running a server, design decisions in `docs/rfc/` |

## The name

```
NOTEN + WART → notenwart
```

*Noten* is German for sheet music, and a *Wart* is a keeper – as in *Torwart*, the goalkeeper. In German orchestras and
bands the *Notenwart* is the member who looks after the sheet music: keeps the library, hands out the parts and
collects them again. Few people outside music know the word, and even inside the job happens in the background – until
a part is missing. Say *NOH-ten-vart*.

## Licence

notenwart is free software under the [GNU AGPL-3.0-or-later](LICENSE). The API description in `api/` is under the
[MIT licence](api/LICENSE), so clients can be written under any licence. The name and logo are not covered by these
licences. The licences of what others made and is in the program: `notenwart licenses`.

Operators are responsible for the rights to the sheet music they upload and share; notenwart only provides the
software.

Contributions are welcome under the [Developer Certificate of Origin](https://developercertificate.org/): sign off
every commit (`git commit -s`).
