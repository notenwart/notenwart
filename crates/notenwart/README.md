# notenwart

The program `notenwart`: the library's web app and its API, with kernoid (accounts, sign-in) and aktujo (documents) in it.

Part of **notenwart** – sheet music for choirs, orchestras, bands and music schools: a self-hosted library in one program.
A [falkOSS](https://falkoss.org) project: everything included, no telemetry.

For one person on their own computer it needs nothing else ([guide](https://notenwart.dev/guide/local/)):

```sh
cargo install --locked notenwart
notenwart local
```

A server needs PostgreSQL 18 and a settings file, which [Running a server](https://notenwart.dev/operations/) explains:

```sh
notenwart set-up --organisation "Town Band" --administrator anna@example.org
notenwart serve
```

Documentation: https://notenwart.dev/ · Source: https://github.com/notenwart/notenwart · Licence: AGPL-3.0-or-later.
