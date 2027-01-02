---
title: Contributing
nav_order: 7
permalink: /contributing/
---

# Contributing

notenwart is one repository: the Rust workspace in `crates/`, the web app (Vite, Svelte 5, TypeScript) in `web/`, built
into the binary, the API description in `api/` and this documentation in `docs/`. It stands on kernoid (accounts,
sign-in, events) and aktujo (documents): what they have is not built again here. The design is in
[RFC 0001]({{ '/rfc/0001/' | relative_url }}).

## Set up

Requirements: Rust (the toolchain in `rust-toolchain.toml`; rustup fetches it), CMake, Node.js 26 with pnpm, PostgreSQL 18.

```sh
pnpm --dir web install
pnpm --dir web build                     # first: the binary has the web app in it
cp deploy/notenwart.toml notenwart.toml  # fill in the database, the paths and the key
cargo run -p notenwart -- set-up --organisation "Town Band" --administrator anna@example.org
cargo run -p notenwart -- serve          # http://notenwart.localhost:18080/notenwart/
pnpm --dir web dev                       # the web app alone: http://notenwart.localhost:5173/notenwart/
```

## The Rust workspace

Each layer uses only the ones below it:

| Crate | What |
|---|---|
| `notenwart-core` | The domain without I/O: roles, built-in instruments, the plan of an import, PDF pages |
| `notenwart-store` | notenwart's tables (`migrations/` for PostgreSQL, `migrations-sqlite/` for one device) and every SQL query on them, one function each |
| `notenwart-service` | Every command and query: takes the caller, checks the role, answers with plain data or an error; no HTTP |
| `notenwart-api` | The HTTP API (axum): takes the request apart, calls the service, turns the answer into HTTP |
| `notenwart-web` | The built web app and its Content-Security-Policy |
| `notenwart-tui` | The terminal interface: a client of the HTTP API that uses none of the crates above |
| `notenwart` | The program, put together with kernoid and aktujo; the tests of the whole server in `tests/` |

## Checks

Every change passes all of these before it is committed – CI runs the same:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
pnpm --dir web check
pnpm --dir web test
pnpm --dir web build
python3 scripts/licenses.py --check     # after the build; without --check it writes the files anew
```

**Two databases.** A query is one text for PostgreSQL and SQLite (`ask!` in `db.rs`); where they differ, SQLite's own stands beside it.
The compiler checks PostgreSQL's; SQLite's is checked only when it runs, so every query has a test that runs on both:
`crates/notenwart-store/tests/both.rs`, and `everywhere` in `crates/notenwart/tests/`. A new migration goes into both folders.

The tests of the server need a PostgreSQL in which they may make databases and roles; without it they do nothing and
say so, or run on a device alone. Each makes its own database:

```sh
export NOTENWART_TEST_POSTGRES=postgres://postgres@127.0.0.1:5432/postgres
```

**The container image** is built and tried by CI, for x86-64 and ARM64. With Docker: `docker build -t notenwart:local .`, then
`scripts/image-check.sh` – it fills a library with `scripts/rehearse.py`, backs it up, restores it and compares everything.
`rehearse.py` works with any new server on this machine. After a change to `deploy/*.sh` try both ways without the image, too:
the scripts run under BusyBox there, whose tools take less than others.

**The program of a package** is tried where it was built: `scripts/local-check.py target/release/notenwart` starts it as an app
does, with an invented library, and works with every build. Nothing here runs Windows but CI, which runs the tests there without
PostgreSQL.

## Rules

- **English** in the repository – code, comments, docs, commits. The UI's source strings are English and translated in
  `web/src/lib/i18n/de.ts`; a test finds what is missing there and what is no longer used.
- **The name** is always lowercase: notenwart, also at the start of a sentence.
<!-- REUSE-IgnoreStart -->
- **Licence header:** every new source file starts with `SPDX-License-Identifier: AGPL-3.0-or-later`; files in `api/`
  with `MIT`. Never copy server or web code into `api/` – it only describes the HTTP API.
<!-- REUSE-IgnoreEnd -->
- **The API is described in the code** (utoipa). After a change: `cargo run -p notenwart -- openapi > api/openapi.json`,
  then `pnpm --dir web api` (CI checks both).
- **Every command checks the role**, in `notenwart-service`, and every new rule gets a test in `crates/notenwart/tests/`.
- **Dependencies:** as few as possible. Each direct one has its reason in `dependencies.toml`. `Cargo.toml` has open
  ranges, `Cargo.lock` what is built; nothing younger than two weeks, except the fix of a security advisory.
- **SQL** is checked at compile time against `crates/notenwart-store/.sqlx/`. After changing a query, run
  `cargo sqlx prepare` in `crates/notenwart-store` with `DATABASE_URL` at a database that has the migrations, and commit
  the result. Migrations are append-only once they are on `main`.
- **Privacy:** no tracking, no telemetry, no fonts or scripts from elsewhere; collect only what a feature needs –
  members are often minors. No personal data in tracked files, not even in tests or examples.
- **Unverified things** are marked `OPEN` in code and docs.
- **Changelog:** a line under `[Unreleased]` in `CHANGELOG.md` for every user-visible change.

## Commits

Contributions are accepted under the [Developer Certificate of Origin](https://developercertificate.org/) – sign off
every commit:

```sh
git commit -s
```

## Releases

Raise the version in `Cargo.toml`, `web/package.json` and the image in `deploy/` and `docs/`, write `api/openapi.json`
again (it carries the version), turn `[Unreleased]` in `CHANGELOG.md` into the version's section with its date – the
day of the tag, so set it last –, and check with `scripts/release-check.sh X.Y.Z`. A tag `vX.Y.Z` on a commit of
`main` starts the release: it builds and tries the container image and the packages with the program, and waits for a
maintainer's approval before anything is published: every crate on crates.io, the container image, the release on
GitHub with the packages, their checksums and a statement of where they were built (`gh attestation verify`). A tag
cannot be moved: start `binaries.yml` and `image.yml` by hand before it. Try the crates before with `cargo publish
--workspace --dry-run --allow-dirty`, after `pnpm --dir web build` – `notenwart-web` is packed with the web app in it.
A new crate needs its placeholder on crates.io first (falkoss/starterpack, `docs/setup.md`).

## This documentation

The site on notenwart.dev is built from `docs/` with Jekyll and the Just the Docs theme and published by GitHub
Actions (`.github/workflows/pages.yml`, the shared workflow of falkoss/starterpack); pull requests only build it. Pages have
front matter with `title`, `nav_order` and `permalink`.
`docs/assets/` holds copies from [notenwart/brand](https://github.com/notenwart/brand) – copy them again after a
change there, never edit them here. The user guide is there three times, in `docs/guide/`, `docs/de/` and `docs/pl/`: change
all. The pictures in `docs/assets/screenshots/` show invented people and works only. The documentation's text is under
CC BY 4.0.
