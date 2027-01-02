# CLAUDE.md – project rules for Claude Code

## Context

notenwart: self-hosted sheet music library for choirs, orchestras, bands and music schools. Free software under
**AGPL-3.0-or-later**, except `api/` (the OpenAPI description), which is **MIT**. GitHub organization `notenwart`,
repository `notenwart`. A project of falkOSS – Falcon Lake Open Source Software gUG (haftungsbeschränkt) i. G.
**Built on kernoid and aktujo since 0.2.0:** `docs/rfc/0002-on-one-device.md` is about `notenwart local`; `docs/rfc/0001-on-kernoid-and-aktujo.md` has the design, the phases and the list
of what 0.1.0 had and is still missing – read it before any work and keep it up to date.

## Working rules

- **Language:** everything in this repository is English (code, comments, docs, commits). The UI's source strings
  are English and translated in `web/src/lib/i18n/` (German first).
  Talk to the maintainer in German.
- **Name:** always lowercase – **notenwart**, also at the start of a sentence and in titles ([notenwart/brand](https://github.com/notenwart/brand)).
  Environment variables keep `NOTENWART_`.
<!-- REUSE-IgnoreStart -->
- **Licence header:** every new own source file (Rust, TypeScript, Svelte, SQL, YAML, shell) starts with
  `SPDX-License-Identifier: AGPL-3.0-or-later`; files in `api/` use `MIT`; texts in `docs/` are CC BY 4.0 (REUSE.toml),
  copies of the brand's artwork CC BY-ND 4.0. CI checks REUSE and a DCO sign-off on every commit.
<!-- REUSE-IgnoreEnd -->
- **The API description is MIT:** never copy server or web code into `api/`. It is written from the code (utoipa):
  `cargo run -p notenwart -- openapi > api/openapi.json`, then `pnpm --dir web api`.
- **Nothing twice:** what kernoid (accounts, sign-in, sessions, export, erasure) or aktujo (documents, files, spaces, OCR)
  has is used, not built again. If something is missing there, note it in the RFC (`K1` …) instead of building it here.
- **Public from day one:** no personal data in tracked files – no names, user names, home paths, hostnames, keys,
  and no real data of pilot users (pupils, teachers).
- **Copyright of sheet music is the operator's responsibility.** The software offers neutral tools and enforces
  nothing.
- **Privacy:** no tracking, no telemetry, no externally loaded fonts or scripts; collect only what a feature needs
  (members are often minors). Members never see other members' data; addresses only for the roles admin and library.
- **Layers:** `notenwart-core` (domain, no I/O) ← `notenwart-store` (every SQL query on the schema `notenwart`) ←
  `notenwart-service` (every command and query; takes the caller, checks the role, no HTTP) ← `notenwart-api` (axum: takes
  the request apart, turns the answer into HTTP) and `notenwart-web` (the built web app) ← `notenwart` (the program).
  `notenwart-tui` stands apart: a client of the HTTP API that uses none of these crates.
- **Every command checks the role** in `notenwart-service`; add a test for each new rule in `crates/notenwart/tests/`.
- **Never delete (your own actions):** move files to `_to_delete/` (git-ignored) instead.
- **Verified before claimed:** mark what can't be verified as `OPEN` in code/docs.
- **After every change:** the checks in `docs/contributing.md`. Commit only when green. The server's tests need
  `NOTENWART_TEST_POSTGRES`. Every query has a test on both databases
  (`tests/both.rs`), and a migration goes into both folders. After SQL changes `cargo sqlx prepare` in `crates/notenwart-store`; commit its `.sqlx/`.
- **Commits:** signed off (`git commit -s`, DCO). Push only after asking the maintainer.
- **Dependencies:** own code first; every direct one has its reason in `dependencies.toml`. Open ranges in
  `[workspace.dependencies]`; what `Cargo.lock` has is at least 14 days old (`scripts/check-age.py`), a security fix may be
  younger (`SECURITY_FIXES` there). A `cargo deny` finding is ignored only with a written reason in `deny.toml`.
- **Migrations** are append-only: never edit one that is on `main`; add a new one.
- **Licences of what is in the program:** `licenses.toml` and `scripts/licenses.py` (an unchanged copy of kernoid's) write
  `crates/notenwart/licenses.txt` and `web/public/licenses.txt`; again after every change of a dependency.
- **User guide:** `docs/guide/`, `docs/de/` and `docs/pl/` say the same; change all. Pictures show invented people and works only.
- **Releases:** see `docs/contributing.md`.

## Layout

```
Cargo.toml               workspace: open version ranges, lints; rust-toolchain.toml, rustfmt.toml, deny.toml
dependencies.toml        why each direct dependency from outside the falkOSS stack is there
crates/notenwart-core/   role.rs, instruments.rs (built-in ones, en/de/pl), import.rs (the plan of an import), works.rs (what is
                         accepted about works and parts), sharing.rs (who plays from which part), pdf.rs,
                         recognition.rs (what the lines on a page say: title, names, part)
crates/notenwart-store/  db.rs (PostgreSQL or SQLite, `ask!`), migrations/ (schema notenwart, for all phases), migrations-sqlite/ and sqlite.rs,
                         device.rs (one device: RFC 0002), moving.rs (a library as rows), libraries.rs, works.rs (with sources and parts),
                         ensembles.rs, instruments.rs, sharing.rs (who sees which part), privacy.rs (export and erasure of
                         a person); .sqlx/
crates/notenwart-service/ place.rs (a server or one device), moving.rs (a library as a file), library.rs (status, setting up), people.rs, import.rs, works.rs, catalogue.rs
                         (instruments), ensembles.rs, documents.rs (PDFs as documents of aktujo), sharing.rs (the
                         jobs: groups and audiences in aktujo in step with the tables, the bin), pictures.rs (pages
                         as pictures: the only place that knows what draws them), recognition.rs (first pages, the parts in
                         a file), ai.rs (the AI an operator may connect), holder.rs (kernoid asks it for a
                         person's data and before erasing an account), error.rs (what is refused, with codes)
crates/notenwart-api/    lib.rs (routes; people), works.rs, music.rs (instruments, ensembles), views.rs (what goes over
                         the wire), answers.rs (refusals → HTTP)
crates/notenwart-tui/    client.rs (sign-in, requests), console.rs (state, keys, mouse; no terminal, no server), draw.rs, run.rs (the terminal),
                         texts.rs (English, German, Polish; a test compares it with the web app's), theme.rs, clean.rs (what a server
                         says does not steer the terminal)
crates/notenwart-web/    the web app's build in web/ (git-ignored), its headers
crates/notenwart/        local/ (notenwart on one device: folder and key, what an app and the program say to each other), lib.rs (kernoid, aktujo and notenwart put together), settings.rs ([notenwart] beside aktujo's), health.rs, main.rs (serve, local, set-up, tui, healthcheck, openapi, licenses),
                         tests/ (the whole server against PostgreSQL; size.rs measures large libraries)
web/                     Vite + Svelte 5; src/App.svelte (shell), src/routes.ts, src/pages/, src/lib/
  src/lib/router.svelte.ts  page, goto, at() – the app is at /notenwart/, so every own path goes through at()
  src/lib/i18n/          t('English text') and the dictionaries de.ts and pl.ts – add every new UI string to both
api/openapi.json         API description, written by `notenwart openapi` (MIT); CI checks it matches the code
Dockerfile               the image: web app, program, licences; tried by scripts/image-check.sh in .github/workflows/image.yml
deploy/                  compose.yaml with server.toml, env.example, Caddyfile, postgres-init.sh; backup.sh and restore.sh (POSIX sh,
                         run under BusyBox in the image); notenwart.toml: settings to start from without containers
scripts/local-check.py   tries a built program as a library on one computer, as .github/workflows/binaries.yml does with each package
scripts/rehearse.py      fills a new server with an invented library and compares what everyone gets later
docs/                    the site for notenwart.dev (Jekyll + Just the Docs); guide/ and de/ the user guide, rfc/ the design decisions
CHANGELOG.md             a line under [Unreleased] for every user-visible change
```
