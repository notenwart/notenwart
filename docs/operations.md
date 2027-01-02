---
title: Running a server
nav_order: 4.5
permalink: /operations/
---

# Running a server

One program with its database: that is a notenwart. The quickest way is the container image with Docker Compose; it also
runs [without containers](#without-containers).
{: .fs-5 .fw-300 }

What people do in the browser – first steps, people, roles – is in the [user guide]({{ '/guide/' | relative_url }}); every setting
in [Configuration]({{ '/configuration/' | relative_url }}).

## What it needs

- A machine with x86-64 or ARM64 and **4 GiB of memory for the server, at least 2 GiB**, PostgreSQL not counted. The
  processes that read files share three quarters of it, up to 1 GiB each and more with more memory; with 2 GiB a stack of
  large scans may be refused. On Linux this goes by control groups of version 2: `stat -fc %T /sys/fs/cgroup` says `cgroup2fs`.
- PostgreSQL 18, which the Compose file brings.
- Space for the originals: what is uploaded, and every part once more.
- A **host name with HTTPS**, by the Caddy in the Compose file, a proxy of your own, or a certificate in the settings. Without
  HTTPS there is no playing without a connection, no passkeys and no push. **The address cannot be changed later.**

One server is one process on one database: do not start two.

## With Docker Compose

Take the folder [`deploy/`](https://github.com/notenwart/notenwart/tree/main/deploy) of the version you want to run and, in it:

```sh
cp env.example .env             # fill in every value; it says how
docker compose run --rm notenwart set-up --organisation "Town Band" --administrator anna@example.org --name Anna
docker compose up -d
```

`set-up` makes the organisation and its administrator and prints a **link, valid once and for a day**, where they choose a
password. Then they sign in at the address, give the library a name and a language, and are its first admin; the page
*System* leads on. Run again, `set-up` changes nothing.

| File | What |
|---|---|
| `.env` | the address, the main key, the passwords of the database, and what is left to choose. **Keep it to yourself** (`chmod 600 .env`) |
| `server.toml` | everything else: [Configuration]({{ '/configuration/' | relative_url }}) |
| `compose.yaml` | the server, PostgreSQL, Caddy and backups |
| `Caddyfile` | Caddy's settings |

The server (`ghcr.io/notenwart/notenwart:0.3.0`, for x86-64 and ARM64) runs as a user without rights, 65532, on a file system it can only
read, and writes to two volumes: `originals` and `key`. Docker asks every half minute with `notenwart healthcheck` whether it
reaches its database and the originals: `docker compose ps` says `healthy`, and `docker compose logs notenwart` what happens.
The licences of what is in it are at `/usr/share/doc`; `docker compose run --rm notenwart licenses` prints those of the program.

### HTTPS

`COMPOSE_PROFILES=https` in `.env` starts **Caddy** in front, which gets a certificate from Let's Encrypt by itself. The host
name has to lead to the machine, with the ports 80 and 443 open to the world.

**A proxy of your own** goes to `127.0.0.1:18080` and

- sends `X-Forwarded-For`, `X-Forwarded-Host` and `X-Forwarded-Proto` and overwrites what a client sent of them,
- lets bodies as large as `notenwart.largest_upload` through, 200 MiB unless you say otherwise,
- compresses `application/json`, best: with thousands of works the lists are large, and notenwart does not compress them.

The server believes these headers from `kernoid.http.trusted_proxies` alone, in the Compose file its own network. It does
not start where passwords would travel in the open.

### Trying it on one computer

Without HTTPS, for this machine alone: `.env` has three lines for it. Then open
<http://notenwart.localhost:18080/notenwart/>.

## Without containers

`cargo install --locked notenwart` builds the program, with the web app in it; it needs Rust, a C compiler, CMake and Perl. In
PostgreSQL there are two roles: one that owns the tables, and one the server works as, which owns nothing.

```sql
CREATE ROLE notenwart LOGIN PASSWORD '…';
CREATE ROLE notenwart_server LOGIN PASSWORD '…';
CREATE DATABASE notenwart OWNER notenwart;
```

[`deploy/notenwart.toml`](https://github.com/notenwart/notenwart/blob/main/deploy/notenwart.toml) is a file of settings to start
from. The folder of the `key_file` has to be there. Then, as a user of its own without rights:

```sh
notenwart set-up --organisation "Town Band" --administrator anna@example.org
notenwart serve
```

Both read `notenwart.toml` in the current folder, or what `--config` or `NOTENWART_CONFIG` says. `serve` makes or updates the
tables first. Under systemd give it `MemoryMax=4G`, `TimeoutStopSec=90` and `Restart=on-failure`: it ends with an error when
it loses its hold on the database, for instance because the disk is far too slow.

## Updating

1. Read the [changelog](https://github.com/notenwart/notenwart/blob/main/CHANGELOG.md), and make a [backup](#backup).
2. Take the files of the new version's `deploy/`, but keep `.env` and `server.toml`.
3. `docker compose pull && docker compose up -d`. The server updates its tables when it starts.

There is no way back to an older version but restoring the backup. **The data of 0.1.0 cannot be taken over:** 0.2.0 is set up
anew, in a database and folders of its own.

## Roles

| Role | What it is for |
|---|---|
| `admin` | everything in the library: people and their roles too |
| `library` | looks after works, files, parts, instruments and every ensemble; sees the people |
| `leader` | looks after the members and works of the ensembles they lead, and sees these works with every part and file |
| `member` | sees their own ensembles, what these play, and of it the parts for what they play themselves |

The roles are notenwart's. An admin makes **accounts** for new people, and a new link to choose a password for whoever has
not used theirs yet. A link for someone who has signed in before takes the right to manage the accounts of the organisation
in kernoid – an administrator has it.

People are added one by one or from a CSV file. notenwart sends no mail: whoever adds people hands them their link.
Taking someone out of the library leaves their account in place; that one is deleted in kernoid.

- A **request to erase** an account is refused while the person has printed parts on loan or is the library's only admin.
- An administrator who **deletes** a deactivated account is not stopped by either. Look first: give someone else the role
  `admin`, or the library has none.

The operator's **administrator of the organisation** is something else than an admin of the library: they manage the accounts at
`/app/`. Whoever `set-up` named is both.

## Files

A PDF may have at most 200 MiB, or what `notenwart.largest_upload` says. **What is deleted stays for
30 days:** when a work, a file or a part is deleted, its documents go into the bin of the library's space in aktujo, and a
night after the 30 days they are gone for good. An admin or someone with the role `library` finds them there, and can take
them out or delete them at once, through aktujo's API.

**Links of aktujo.** Besides notenwart's guest links, which show parts only, aktujo's API can make a link to any document of a space,
for people without an account; in the library an admin or someone with the role `library` can. A link that does not allow
downloading shows PDFs and pictures (PNG, JPEG, WebP, GIF). Any other file, a recording for instance, is named there but not
given: it needs a link that allows downloading.

**Who sees what** is brought in step in the space by a job after every change, at the start and every hour. If a library is
out of step for longer, the log says "the sharing of a library is not in step" and why.

## Recognition

The server reads the text of every PDF, and of scans the picture of each page – in the background, in processes of their
own. That takes a processor for some seconds a page: after a large import of scans, hours. "Recognise parts" waits until its
file was read.

### An AI for first pages

An AI can look at first pages as well; it also reads clef, key and time signature. It is off unless the settings
name one:

```toml
[notenwart.ai]
provider = "anthropic"    # or "openai": anyone with chat completions as OpenAI has them, also on your own computer
key = "…"                 # better in the environment: NOTENWART__AI__KEY
# url = "http://localhost:11434/v1"
# model = "…"             # needed for "openai"
# pictures = false        # only the text of the page, not its picture
```

**The text and the picture of first pages then leave your server** for whom you chose, whenever the staff has one
recognised or uploads the first file of a work. Whether you may send them there – sheet music is under copyright, and names
may be on it – is for you to settle. Anthropic keeps what is sent to the model that is asked by default for 30 days; take
another with `model` if that is too long.

## Backup

A backup needs all of these:

1. the PostgreSQL database, all schemas: `kernoid`, with aktujo's tables in it, and `notenwart`
2. the originals: the folder, or the storage that speaks S3
3. `encryption.main_key` from the settings – `NOTENWART_MAIN_KEY` in `.env`
4. aktujo's `key_file` – in the volume `key`, made at the first start

**Without both keys nobody can read the rest; with them and a backup, anyone can.** So they are kept apart: print them once and put
them into a password manager or a safe.

```sh
(umask 077; docker compose run --rm -T backup /backup.sh --keys > keys.txt)   # once; then away with it from here
docker compose run --rm -T backup /backup.sh                                  # every night
```

The server goes on running meanwhile. `backup.sh` makes a folder `backups/notenwart-<time>` with the database, the originals and
their check sums, readable by root alone. What the database names is in it: originals are copied before the database and those
that came meanwhile after it. It has everything each time, deletes nothing and copies nothing elsewhere – for cron, for example:

```sh
#!/bin/sh
set -eu
cd /srv/notenwart
docker compose run --rm -T backup /backup.sh
rsync -a backups/ backup.example.org:notenwart/          # another place
find backups -mindepth 1 -maxdepth 1 -name 'notenwart-*' -mtime +14 -exec rm -r {} +
```

With originals in S3 the script does not work: back the database up with `pg_dump` first and the storage with its own tools
after it, and let deleted objects stay for a day.

### Restoring

Into an **empty place** only: where there are tables, originals or another key, `restore.sh` stops, and nothing was changed. On a
new machine, with the files of `deploy/`:

1. `.env` with the **same address and the same `NOTENWART_MAIN_KEY`** as before; the passwords of the database may be new.
   `server.toml` as it was. The backup into `backups/`.
2. Restore, and start:

   ```sh
   docker compose run --rm -T backup /restore.sh notenwart-2027-01-31T020000Z - < keys.txt
   docker compose up -d
   ```

3. Sign in, and open a part. Delete `keys.txt` from the machine.

The first start may take a minute longer: the server waits until the one that was backed up counts as gone. **Do not let both
run** – the old one would send its notices, too. A missing key, one that belongs to another backup or a damaged file is named
before anything is written; if restoring fails later, it takes back what it did. Sessions, passwords, passkeys and guest links
work as before.

To restore over a server that is there, take its volumes away first: `docker compose down --volumes` **deletes them for good**, so
back up what is in them.

**Whoever had their data erased after the backup comes back with it.** The originals hold a list of who was erased, and the server
erases them again when it starts – but only those on the list as it was in the backup. Keep note of later ones, and erase them
again after restoring. OPEN: nothing in notenwart puts them on that list by itself.

**Try it** once, on another machine, before you rely on it. This was done with 0.2.0 on macOS without containers: a library with
works, parts, recordings, markings, a loan and a guest link was backed up while it was used, restored into an empty database, and
everything five people and a guest get was the same. OPEN: at the size of thousands of works.

### Without containers

The scripts are the same and take `pg_dump` and `psql` of PostgreSQL 18; the variables they read are at their beginning:

```sh
export PGHOST=127.0.0.1 PGDATABASE=notenwart PGUSER=notenwart PGPASSWORD=…
export NOTENWART_ORIGINALS=/var/lib/notenwart/originals NOTENWART_KEY_FILE=/var/lib/notenwart/aktujo.key
export KERNOID__ENCRYPTION__MAIN_KEY=… NOTENWART_BACKUPS=/srv/backups
deploy/backup.sh
deploy/restore.sh notenwart-2027-01-31T020000Z keys.txt    # as the server's user
```
