---
title: "0002 On one device"
parent: Design
nav_order: 2
permalink: /rfc/0002/
---

# 0002 On one device: a library without a server

State: built, in no release yet. What is not verified or not decided is marked OPEN. What people see of it is in the [user guide]({{ '/guide/local/' | relative_url }}).

## Summary

`notenwart local` is the same program and the same web app, for one person on their own computer: no Docker, no PostgreSQL, no
settings, no account. The library can move to a server later. Two places that are kept in step are not part of it; what is stored
is made so that they can come.

## Place

A caller is at a place: an organisation on a server, or a device (`notenwart-service/src/place.rs`). On a device there is one person,
an admin, and the documents are in one space that aktujo keeps locally. What takes other people – accounts, invitations, guest
links, notices, requests about personal data – asks for the server, and a device refuses it with `server_only` (404). The web app
does not show it: `/status` says `local`.

## Data

One folder:

| | |
|---|---|
| `notenwart.json` | the format, the name of the key and how to tell whether one is right; nothing about anyone |
| `notenwart.db` | notenwart's tables, SQLite encrypted by SQLCipher |
| `copies/` | `<version>.db`: the tables as they were before a migration from that version, with the same key; the newest three |
| `aktujo/` | the space with the documents, as aktujo keeps it, encrypted |
| `lock` | held by the one program that works in the folder |

One random secret of 32 bytes opens it. The keys of the parts are made from it with HMAC-SHA-256, each under a name of its own. The
secret is in the key store of the system, in a file (`--key-file`), or with the app that starts the program; never in the folder. If
it is gone, so is the library: an export is the backup.

**One store, two databases.** A query is written once. The macro `ask!` checks its text against PostgreSQL when it is compiled and
turns it into SQLite's for a device; where that does not do, SQLite's own text stands beside it. Ids are UUIDs, moments UTC text with
microseconds, lists JSON. Every query is tested on both. The
program closes the SQLite file before it ends (`Local::end`): an open one can crash SQLCipher while the process exits.

**Before a migration** the tables are copied (`VACUUM INTO`, which encrypts with the key of the connection), and the copy is written
once more to see that the migration has room. Without a copy nothing is migrated (`failed`, code `folder`). To go back, a person puts the
copy in the place of `notenwart.db`, without the files `-wal` and `-shm` beside it, and starts the older program. That is for a mishap
right after an update: what aktujo keeps is not in the copy, an older aktujo may not read it any more, and what was done since is missing.

## Who gets an answer

The program listens on 127.0.0.1 alone. That is not enough: every web page and every program of the computer reaches it there.

- **Web pages:** a request with another `Host`, or from another origin by `Origin` or `Sec-Fetch-Site`, is refused (`guarded` of
  aktujo).
- **Programs:** nothing of the API answers without a session. One is given for a link that works once – ten minutes if it was
  printed in a terminal –, or to the app for the secret it started the program with. Sessions are in memory and end with the program.

A program that runs as the same person and reads the memory or the key store is not kept out; nothing on that computer could.

## An app that starts it

`notenwart local --app --dir … [--port …]` is for an app. It writes one line of JSON to the standard input:
`{"secret": "<64 hexadecimal digits>"}`, and if it likes `key` (that of the folder, if the app keeps it), `name`, `library` and `language`, to
set the library up at once. It reads one line of JSON for each state from the standard output: `starting`, `waiting` (for the key
store), `migrating`, `ready` with port and version, or `failed` with a code: `key_store`, `key`, `port`, `folder`, `in_use`, `newer_data`,
`other`. Closing the input stops the program in order, and so does the app's end, however it comes. The port does not change by
itself: what a browser keeps belongs to it.

## Moving

`GET /local/export` gives a ZIP that ends in `.notenwart` (a browser may unpack a `.zip` by itself): `notenwart.json` with the rows, and
the originals under their SHA-256. It is not encrypted; a person has to be able to open it without notenwart.

An admin reads it into a library without works and ensembles, on a server or another device:

1. `POST /library/import?trial=true` with `notenwart.json` checks everything and says what would come and which files are missing.
2. `PUT /library/files/{sha256}` brings them one by one. Until the rows are there, they are on their way into the bin, so what is
   broken off leaves nothing behind, and goes on where it was.
3. `POST /library/import` writes all rows in one transaction.

Rows are taken from a stranger: each is checked as if it were typed, and names only what is in the same file. Ids stay the same, which
keeps a library from being read in twice. What names the one person names the admin who reads it in. Both places have to write the
same format.

## What a later step needs

Keeping devices and a server in step would go through the space, whose records aktujo carries between devices already. For that,
ids are made where a thing is made and never change; documents are named by the hash of their file when they move; moments are UTC; and
no table holds anything about the device itself but `device`. **OPEN**: how two changes of one work are brought together, and what to
do about a work that one place deleted. Deleted rows leave nothing behind today.
