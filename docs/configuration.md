---
title: Configuration
nav_order: 5
permalink: /configuration/
---

# Configuration

One file in TOML: `/etc/notenwart/server.toml` in the container, `notenwart.toml` in the current folder without one, or where
`--config` or `NOTENWART_CONFIG` says. A setting that does not exist is an error, so a slip does not go unnoticed.
{: .fs-5 .fw-300 }

**Variables of the environment win over the file.** Two underscores separate the levels, in capitals:

| In the file | In the environment |
|---|---|
| `public_url`, `key_file` | `AKTUJO__PUBLIC_URL`, `AKTUJO__KEY_FILE` |
| `[kernoid.database] url` | `KERNOID__DATABASE__URL` |
| `[notenwart] largest_upload` | `NOTENWART__LARGEST_UPLOAD` |

Secrets belong there, not in the file. Lists are written as in TOML: `KERNOID__HTTP__TRUSTED_PROXIES='["10.0.0.0/8"]'`.

## A server

| Setting | What | Without it |
|---|---|---|
| `public_url` | the address people use: scheme and host name, nothing after it. **Cannot be changed later** | required |
| `key_file` | the file with aktujo's key; made at the first start, in a folder that has to be there. Belongs to every [backup]({{ '/operations/' | relative_url }}#backup), apart from the rest | required |
| `notenwart.largest_upload` | the largest PDF, in MiB: 1 to 256 | `200` |

## An AI for first pages

Off unless `[notenwart.ai]` is there. What then leaves the server is in
[Running a server]({{ '/operations/' | relative_url }}#an-ai-for-first-pages).

| Setting | What | Without it |
|---|---|---|
| `notenwart.ai.provider` | `anthropic`, or `openai` for anyone with chat completions as OpenAI has them | required |
| `notenwart.ai.key` | the key; best as `NOTENWART__AI__KEY` | required for `anthropic` |
| `notenwart.ai.url` | another address, such as `http://localhost:11434/v1` | the provider's |
| `notenwart.ai.model` | the model | Anthropic's, chosen by notenwart; required for `openai` |
| `notenwart.ai.pictures` | whether the picture of a page is sent, or its text alone | `true` |

## Accounts, database and storage

Everything below `[kernoid]` is kernoid's, and [its documentation](https://kernoid.dev/configuration/) has all of it. What a
notenwart needs or may want:

| Setting | What | Without it |
|---|---|---|
| `kernoid.http.listen` | address and port to listen on. Beyond the machine itself only with a certificate or trusted proxies | `0.0.0.0:8080` |
| `kernoid.http.trusted_proxies` | the proxies whose `X-Forwarded-…` headers are believed | none |
| `kernoid.http.tls.certificate`, `.key` | files with a certificate, for HTTPS without a proxy | none |
| `kernoid.http.acme.contact`, `.terms_agreed` | a certificate from Let's Encrypt without a proxy | none |
| `kernoid.http.public_scheme`, `.public_port` | `http` and a port, to try it without HTTPS | `https`, the usual port |
| `kernoid.database.url` | PostgreSQL, as the role the server works as | required |
| `kernoid.database.migrate_url` | the same as the owner of the tables, who updates them at the start | `url`; then the server's role has to own them |
| `kernoid.database.max_connections` | how many connections kernoid keeps open | `10` |
| `kernoid.blob.kind`, `.path` | `folder` and an absolute path, where the originals are | required |
| `kernoid.blob.kind = "s3"`, `.endpoint`, `.region`, `.bucket`, `.access_key_id`, `.secret_access_key` | storage that speaks S3 instead | |
| `kernoid.encryption.main_key` | 64 hexadecimal digits: `openssl rand -hex 32`. Without it nothing can be read again | required |
| `kernoid.mail.notification_from` | the sender of notices by mail | no mail |
| `kernoid.mail.notification_relay.host`, `.port`, `.implicit_tls`, `.username`, `.password` | the mail server they go out through, with TLS | no mail; port `587` |
| `kernoid.log.filter`, `.format` | how much is logged (`info`, `warn` …), and `text` or `json` | `info`, `text` |

The tables of kernoid and aktujo are in the schema `kernoid`, notenwart's in `notenwart`. Originals of at most 64 KiB are kept in
the database, larger ones in the folder or storage.

## In the Compose file

`.env` beside [`compose.yaml`](https://github.com/notenwart/notenwart/blob/main/deploy/compose.yaml) has the address, the main key and
the passwords, which it passes on as the variables above. Its own:

| In `.env` | What | Without it |
|---|---|---|
| `NOTENWART_PUBLIC_URL`, `NOTENWART_MAIN_KEY` | `public_url` and `kernoid.encryption.main_key` | required |
| `POSTGRES_PASSWORD`, `NOTENWART_OWNER_PASSWORD`, `NOTENWART_DATABASE_PASSWORD` | the passwords of the superuser, the owner of the tables, and the server's role | required |
| `COMPOSE_PROFILES=https` | starts Caddy in front | a proxy of your own |
| `NOTENWART_MEMORY` | the server's memory | `4g` |
| `NOTENWART_PORT` | the port on this machine | `18080` |
| `NOTENWART_SUBNET` | the network of the containers | `172.31.76.0/24` |
| `NOTENWART_IMAGE` | another image | the release's |
| `NOTENWART_BACKUPS` | where backups go | `./backups` |

## The program

| Command | What |
|---|---|
| `notenwart serve` | runs the server; makes or updates its tables first |
| `notenwart local [--dir …] [--port …] [--name …] [--key-file …]` | runs a library for one person on this computer, without a server and without settings ([guide]({{ '/guide/local/' | relative_url }})) |
| `notenwart set-up --organisation … --administrator … [--name …]` | sets up an empty server, and prints the administrator's link |
| `notenwart tui [--server https://…]` | shows the library in the terminal, on the server or on another computer; without `--server` it reads `public_url` from the settings, and nothing else ([guide]({{ '/guide/terminal/' | relative_url }})) |
| `notenwart healthcheck` | asks the running server whether it reaches its database and the originals |
| `notenwart openapi` | prints the description of the API |
| `notenwart licenses` | prints the licences of what others made and is in it |
