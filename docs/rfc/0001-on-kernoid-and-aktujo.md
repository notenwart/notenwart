---
title: "0001 On kernoid and aktujo"
parent: Design
nav_order: 1
permalink: /rfc/0001/
---

# 0001 On kernoid and aktujo: notenwart keeps what is about sheet music

State: accepted on 2026-12-25, built with 0.2.0 but for what is OPEN below. Replaces the design of 0.1.0; its code and its specification are on the branch
`pre-aktujo`. What is not verified or not decided is marked OPEN.

## Summary

notenwart 0.1.0 brought everything itself: accounts, sign-in, single sign-on, mail, notifications, files, reading scans,
exports and erasure. [kernoid](https://github.com/kernoid/kernoid) and [aktujo](https://github.com/aktujo/aktujo) have all
of that now, and better. So notenwart becomes one program with both built in, and keeps only what is about sheet music:
works, instruments, ensembles, programmes, loans, markings, splitting, the viewer.

**The rule:** what is missing and useful to others is added to kernoid or aktujo, not rebuilt here.

There is no migration of data from 0.1.0: an installation is set up anew.

## The program

```
browser ──► notenwart (one program, AGPL)
             ├─ kernoid, built in    accounts, sign-in, notifications, jobs, limits, export and erasure
             ├─ aktujo-server        one space for each organisation: PDFs, parts, recordings, reading, search,
             │                       roles, groups, audiences
             └─ notenwart            works, instruments, ensembles, programmes, loans, markings, splitting, viewer
             PostgreSQL (schemas kernoid and notenwart), and a folder or S3 for the originals
```

| What | Where | In notenwart |
|---|---|---|
| Sign-in, passwords, passkeys, second factor, single sign-on, sessions | kernoid | nothing |
| People | kernoid's accounts, each a person in the space | the CSV and what they play |
| Notifications, in the app and by mail | kernoid | the kinds and their texts |
| Reminders, recomputing | kernoid's jobs | the handlers |
| Export and erasure of a person | kernoid | a holder for its own tables |
| Source PDFs, parts, recordings | documents in aktujo | which work and pages they belong to |
| Text layer and OCR | aktujo | rules that know sheet music, as a recogniser |
| Who sees a part | aktujo enforces the audience | the rule that computes it |
| Works, instruments, ensembles, programmes, loans, markings | – | tables of its own |
| Splitting, printing with markings, guest links with a viewer, offline use | – | stays here |

### How they fit together

- `aktujo-server` is the frame: notenwart gives it its routes, its holder and the path of its web app
  (`aktujo_server::Program`), and gets the caller of a request with their organisation. The settings file is aktujo's.
- The tables of kernoid and aktujo are in the schema `kernoid`, notenwart's in the schema `notenwart` of the same database.
  notenwart never reads or writes the others' tables by itself. Alternatives: tables declared as a part of
  `kernoid-db` in the shared schema – rejected, it knows no joins, which programmes, set lists and the rule of visibility
  live from.
- The web app is at `/notenwart/`, the API at `/notenwart/api/v1`. `/` leads there. The two pages that are kernoid's –
  signing in at `/login`, one's account at `/app/` – carry notenwart's name, logo and colour, and so does its mail.
- One server is one process on one database, as aktujo's is.

| Crate | What |
|---|---|
| `notenwart-core` | rules without I/O: roles, the built-in instruments, the plan of an import, what is accepted about works and parts, PDF pages |
| `notenwart-store` | the schema and every SQL query |
| `notenwart-service` | every command and query, with the caller's role checked |
| `notenwart-api` | the HTTP API and its description |
| `notenwart-web` | the web app, built in |
| `notenwart-wasm` | draws PDFs in the browser; part of the web app, not on crates.io |
| `notenwart-tui` | the terminal interface, a client of the HTTP API |
| `notenwart` | the program |

**The terminal interface is a client of the API** (decided by the maintainer on 2026-12-28). In 0.1.0 it worked on the database beside
the running server and asked nobody to sign in; now one process alone holds the documents (aktujo's lease). So `notenwart tui`
signs in at kernoid's API like anyone, sends its session with every request to notenwart's, and ends it on leaving. It works
from another computer as well, knows no secrets of the server, and what someone may do is decided where it is for everyone. It uses
none of notenwart's other crates. It keeps no session: a password and a code are asked for each time, and again when a session ends.
notenwart takes kernoid's sessions alone, not the tokens of its device sign-in, so accounts with only a passkey or single sign-on cannot
use it yet (K14).

## Organisations, people and roles

An organisation is a tenant of kernoid. Its **library** is one space of aktujo, founded when its administrator sets it up;
which one it is, notenwart keeps. Nobody founds other spaces but an administrator of the
organisation, through aktujo's API; they are private to their members and never the library.

| Role | In the space | May |
|---|---|---|
| `admin` | aktujo's own role with every right | people and roles, everything below |
| `library` | read, write, groups, share, link, lock, unlock, purge | the library, every ensemble, who leads |
| `leader` | read | in the ensembles they lead: members, works, single parts, and the works in full with every part and file |
| `member` | read | their parts, their ensembles |

The role is one per organisation; *leading* is per ensemble and needs the role `leader` or higher. Members never see who else
is a member: pupils are often minors. aktujo tells everyone in a space who else is, and kernoid everyone in an organisation who
has a picture, with their addresses. So notenwart stands before both (`gate.rs`): in the library a member reads the
documents they are shown and nothing else, not the members, groups or settings, and links no device of their own; of the
pictures they get their own. Others' pictures go to whoever can lead, and to nobody where the library shows none. A picture
is the account's, chosen at `/app/`; notenwart keeps none.

New documents belong to the space and are shown to the group **staff** – everyone with the role `admin` or `library` –, so
that nothing is shown to all by accident, whichever interface it comes through.

**Being an admin here is not being an administrator of kernoid.** An admin of the library gives roles in it and takes people
out. They make accounts too: a new account has no rights, so nothing is gained by making one. They make links to choose a
password for an account nobody has signed in to yet – a link ends after a day, and people are slow. For an account in use a
link takes kernoid's permission `accounts.manage` as well, and it is never made for an account that holds something the
asker does not hold: otherwise an admin of the library could take over somebody's account, or the server.

An address below one of the organisation's domains is an account's own; any other is a contact address the admin vouches
for, with which people sign in as well.

**Import from a table.** Every row is checked before anything changes. Then accounts are made, persons added, and ensembles
filled in one transaction. The three are kept by different parts of the server, so a failure in between leaves accounts
without an ensemble; the same table can be imported again, and what is there already is left as it is.

## Data model

Everything is keyed by the organisation (`uuid` of kernoid's tenant) through its library, and names accounts by kernoid's
`uuid`; there is no table of people. Documents are named by aktujo's id.

| Table | What |
|---|---|
| `libraries` | an organisation's space, its staff group, language, whether pictures of people are shown, steps ticked off |
| `logos` | the logo of a library or an ensemble, in the table: small, and nothing about a person |
| `instrument_families`, `instruments` | the organisation's catalogue, a copy of the built-in one to begin with |
| `works` | title, composer, arranger, lyricist, publisher, instrumentation, difficulty, duration, source, notes, tags, number at the performing rights society, place in the paper archive |
| `sources` | the PDFs uploaded for a work: document, hash of the file and number of pages |
| `parts` | label, instrument, number, pages of a source, and the document they became |
| `recordings` | document, full or practice, recorded or generated, and the part or voice it is of |
| `ensembles` | name, description, symbol, colour |
| `ensemble_members`, `ensemble_member_plays` | who is in it, who leads, instruments and numbers (none: every number) |
| `ensemble_works` | what it plays |
| `ensemble_groups` | the groups of the space that stand for an ensemble's leaders and for each instrument and number |
| `binned` | documents nothing names any more, since when they belong into the bin and whether they are there |
| `part_grants` | one more part for one member |
| `programmes`, `programme_items` | concerts: works and breaks in one order, each with a note |
| `annotations`, `shared_annotations` | strokes of a person on a part, and of an ensemble's leaders |
| `loans` | printed parts lent, to an account or a name |
| `news` | what people are not told yet; a few minutes |
| `guest_links`, `guest_link_parts` | parts for someone without an account; of the token only its hash |

Not here, unlike 0.1.0: users, sessions, sign-in tokens, notifications and their settings, images of people, the record of
deletions – all kernoid's.

**Accounts in the tables.** Every column that names an account is covered by notenwart's holder: the export contains it, the
erasure removes the row or the name. A test reads the schema and fails for a column nobody covers.

## Files as documents

An uploaded PDF is a document of the space, and so is every part cut from one; the tables say what they are to which work.

- **The same bytes are in a space once**, aktujo sees to that. The same PDF for two works is therefore one document with two
  sources; the same file twice for one work is refused. Parts must never fall together, since each is shown to others: a
  part's PDF carries the part's id as its own identifier.
- A source is read by the hash of its file, a part is the newest version of its document. Other pages make a new version;
  another label or instrument does not. The file is named after work and label as they were when it was made; downloads have
  the names of today.
- Deleting removes the rows at once; documents that nothing names any more go into **aktujo's bin**, shown to the staff
  alone. Uploaded again, a file comes out of it. After 30 days in it they are deleted for good, by a job every night, unless
  somebody took them out through aktujo; then they stay. What the staff puts into the bin through aktujo itself is theirs to
  empty.
- **An older version of a part stays with its document.** Whoever sees the part now can read, through aktujo, the pages it
  had before.
- Pictures of pages are drawn at the server, by one module that alone knows what draws them (`pictures.rs`): aktujo, each in
  a process of its own, as it reads every uploaded file, so that a file made to break its reader breaks nothing else. The
  browser gets finished pictures.
- To split a file, its pages are such pictures. The viewer draws by itself, see "Playing".
- A file has at most 200 MiB or what `notenwart.largest_upload` says, up to the 256 MiB aktujo takes.

## Who sees a part

As in 0.1.0: a member sees a part when one of their ensembles plays its work and they play its instrument there – the same
number, or either side has none. Leaders see every part of their ensembles' works, the files these were cut from, and no
other work of the library: nor do they give one to an ensemble that they do not see. A single part can be granted to one
member, as long as both stay in the ensemble.

aktujo enforces it. For each ensemble there is a group of its leaders, and one for each instrument and number played, with
one for "no number". The audience of a part is computed from the ensembles that play its work:

- always the staff, and the leaders of each ensemble;
- for a part of instrument *i* with number *n*: the groups (*i*, *n*) and (*i*, none);
- for a part of instrument *i* without a number: every group of *i*;
- each person it was granted to.

A source is shown to the staff and to the leaders of the ensembles that play its work. The server's own person is in every
group, since aktujo does not take the last person out of one.

**Twice, and in this order.** The rule is a view, `visible_parts`. notenwart's own API asks it with every request, so a
change counts there at once; then it reads the document as whoever asks, and aktujo decides again. What the space shows –
through aktujo's own interface, on its devices – follows by a job (`sharing.rs`): every change of members, roles, works,
parts, instruments or single parts asks for it, and it always works out the whole library. So it can be repeated, and makes
good what failed or was changed through aktujo: besides, it runs at every start and every hour. It takes away first –
persons out of groups, then audiences – and gives afterwards. Between a change and the end of the job, someone newly in may
be told that their part is being prepared (`not_ready`), and someone who left may still read in aktujo what they read
before.

**Recognition.** aktujo reads every document by itself, scans too. notenwart gives its server the reader with OCR and takes the
lines with their places from it; the rules that make a title, names and a part of them are in `notenwart-core`. "Recognise
parts" goes by what aktujo has read, so a scan just uploaded has to wait: `not_read`. First pages are read on their own,
also of files that are in no work yet, so that an import can be checked before anything is uploaded. What was read is
only ever a suggestion. An AI elsewhere is asked besides if the settings name one, for first pages alone. OPEN: it was
tried with a stand-in in the tests, not yet with a real provider.

**Import of a folder or ZIP.** The browser reads the ZIP, not the server, other than first planned here: a library is
gigabytes, of which the browser reads the list and then one PDF after the other, while the server would have to take
and keep all of it before there is anything to check. Browsers unpack `deflate` themselves, so this takes no library, and what
arrives at the server is what an upload by hand is, with the same bounds.

## Playing

**What draws the pages.** The viewer draws the PDF in the browser with [hayro](https://crates.io/crates/hayro), as
WebAssembly in a worker of its own for each file. Three ways were measured on 2026-12-28 with pages made for it – a part and
a score as vectors, scans in black and white, grey and colour at 300 dots per inch – on an Apple computer, in Chromium and
WebKit; in brackets on its efficiency cores, in place of a phone:

| | hayro in the browser | pdf.js 6.4 | pictures from the server |
|---|---|---|---|
| To load once | 1.8 MB | 0.5 MB, more for some files | nothing |
| First page, 1170 pixels wide: vectors | 28–79 ms (204–543) | 39–57 ms (250–540) | 73–140 ms and the network |
| Scan in black and white, grey | 28–54 ms (165–242) | 51–136 ms (353–662) | 80–182 ms and the network |
| Scan in colour | 117–148 ms (1319) | 44–85 ms (179) | 121–211 ms and the network |
| Zoomed in three times, only what is seen | 9–27 ms, colour 104 (28–187, 422) | the whole page again | not sharp |
| Kept on the device | the PDF | the PDF | 0.4–0.6 MB for each page at 1240 pixels |

All three look alike. hayro was taken: it is as fast as pdf.js where it counts, sharp at any zoom, and the same that draws
PDFs at the server and in kernoid's apps, so one reader has to be trusted instead of two. Pictures from the server are
neither sharp when zoomed in nor smaller, and cost the server a process for each. Colour scans are its weak side; the next
pages are drawn ahead, so it shows with the first one only. OPEN: measured on no real phone yet, and not in Firefox.

It is built twice, with WebAssembly's vectors and without: Firefox has none on 32-bit ARM, which old e-ink tablets have, and
refuses the whole module there. The browser says which it can run, and fetches and keeps only that one. Without vectors scans
took 2.6 to 3 times as long (2026-12-30, in Node.js on an Apple computer), so it is not the one for all. The page fetches and
compiles it and hands it to the workers: fetched by a module worker, it was reported missing offline in Firefox 139 on such a
tablet. OPEN: the cause; Firefox 155 on a computer had it either way.

It is hayro as published, not the copy with changes that kernoid builds from: a published crate can only take that, and the
bounds that copy adds need a clock WebAssembly does not have. What protects here is the worker: a file made to break its
reader ends that worker, whose memory is bounded to 1 GiB, and a page that takes more than 30 seconds is given up. What
hayro does not draw is missing: comments and fields without an appearance of their own, and Asian fonts that are not in the
file.

**Offline.** Whoever chooses an ensemble keeps their parts of it on the device: PDFs and the list of them, for one account.
The server decides, and the device follows whenever it reaches it – at every start, on coming back to the app or the network,
and with every part opened. Parts one does not see any more are removed, new versions fetched. Signing out removes
everything, another account signing in too. When a session has ended, the parts go as well, since it may be that the account
was closed; the choice stays, and the same account finds its parts again after signing in. A device that never comes
online again keeps what it has: nobody can take back what is on it.

**Markings.** What people write on a part is strokes in shares of the page, one layer for each person and one for each ensemble
that plays the work. One's own nobody else sees, not even an admin; an ensemble's is written by whoever leads it and by the staff,
and seen by those who see the part through this ensemble. Whoever does not see the part gets neither, and one's own comes back
with the part; it is deleted when someone leaves the library.

A stroke is on the device first and goes to the server from there. Whoever writes says which state they wrote on; if that has
changed, the server refuses, and the device does what it added and erased to the newer state and sends that. So nothing is
lost between two devices or two leaders. What is not sent yet outlasts the end of a session, for the same account, but neither
signing out nor another account signing in.

**Recordings.** A recording is a document of the space like a part, shown to everyone who sees any part of its work, and to nobody
else. Leaders only read in the space; when one adds or deletes a recording of a work they lead, the server files it, and
notenwart's tables say who did. The type is told by the first bytes, never by what the browser says, and only audio is taken.
Players ask for some of the bytes, which aktujo reads without the whole file. Recordings are not kept on the device.

**Loans and notices.** A loan is a row of notenwart alone: the staff keep them, everyone sees their own. A work that has something
out is not deleted, and neither is the account of whoever has it. An hourly job tells borrowers through kernoid's notifications:
notenwart declares its kinds there, each person chooses in their account how they come, and a notice goes in the transaction that
writes down that it went, so nobody is told twice or not at all. Someone without an account is not told. Whoever chose no
language is told in the organisation's, which becomes the library's when a library is set up and there is none.

What is new in an ensemble – parts, programmes, markings of its leaders – is written down with the change itself and told by a job
that runs every minute: after five quiet minutes, or half an hour if it goes on, so that twenty new parts are one notice; markings
of a part every half hour at most. Who is told is asked then, not when it happened: whoever plays the part, or is in the ensemble,
as of now. Whoever did it is not told, and neither is anyone of a programme that is over or of what is gone again. A part granted
to one person is told to them alone. kernoid keeps the notices;
its own web app shows them only where it has mail and calendars too, so the bell counts them and leads to a page of notenwart that
reads kernoid's inbox. Links in notices are of https alone: a server without it, to try notenwart, tells without them.

**The system page.** Admins see the steps of setting a library up – most seen from the data, three of them ticked: the instruments
checked, a notice arrived, backups made –, what the server can do and how much the library holds. Instead of a test mail of its own
they send themselves a notice: it takes every way they chose, mail among them. How much space files take is not shown: aktujo keeps
the same bytes once and does not say how many there are.

**Export and erasure** are kernoid's, for oneself in the account and for others in the administration; the system page leads to both.
The archive has notenwart's `music.json` – with the names of ensembles, works and parts, not their ids – beside aktujo's and kernoid's
own files.

**Guest links.** A link belongs to an ensemble; the staff and its leaders make, see and stop it, also after whoever made it left. It
names parts, and shows those of them whose work the ensemble still plays – the tables say so with every request, for the list as
for each file. A guest is nobody in aktujo's space: the server reads the file for them, and the secret opens nothing else,
neither here nor in aktujo or kernoid. It has 244 random bits, is shown once, kept as a hash, and comes behind the `#` of the
address and in a header of the requests, so that no log has it. Unknown, ended and stopped look the same. Twenty links that do
not work stop an address (IPv6: its /64) with kernoid's limits, for a quarter of an hour, then twice as long each time. A guest gets
no recordings, no markings and nothing to keep offline but the PDF they save. Links are forgotten 30 days after their end.

A service worker below `/notenwart/` keeps the files of the app, nothing the API answers. The one 0.1.0 left at `/` is
replaced by one that removes its caches, its database and itself, and leads on to the app.

## Phases

| Phase | Result | State |
|---|---|---|
| 1 | aktujo: faster changes, several at once, a server that can be extended, byte ranges | released with aktujo 0.8.0 |
| 2 | the frame: one program, setting up, roles, people, import from a table, all tables | this branch |
| 3a | the library: works, instruments, ensembles, upload, splitting, search | this branch |
| 3b | recognition, "Recognise parts", import of a folder or ZIP | this branch |
| 4a | groups and audiences, single parts for one member, "My music", downloads for members; the bin is emptied | this branch |
| 4b | the viewer, offline, people in bulk, pictures | this branch |
| 5a | programmes with their running order, the set list for a performing rights society | this branch |
| 5b | markings, one's own and shared, offline and on paper | this branch |
| 5c | recordings with a player, speed and A–B repeat | this branch |
| 5d | loans with reminders | this branch |
| 5e | guest links with the viewer | this branch |
| 5f | notices of new parts, programmes and shared markings | this branch |
| 5g | the system page with the steps of setting up and a notice to try; export and erasure tried from end to end | this branch |
| 5h | the terminal interface | this branch |
| 6 | container image, Compose, backup and restore, user guide in English and German, settings, licences, release 0.2.0 | this branch; OPEN: the image was not built yet, CI does it (`image.yml`) |

### What 0.1.0 had and 0.2.0 does not have

The code of 0.1.0 and its tests are on `pre-aktujo`. Nothing here is given up unless it says so.

**Still missing**
- answers are not compressed: 0.1.0 compressed lists, and had a test for it (K5)

**Given up**
- signing in with a link by mail: a password, a passkey or single sign-on instead; invitations are links to choose a
  password
- `NOTENWART_*` settings, `STORAGE`, `SMTP_URL`: kernoid's and aktujo's settings instead
- poppler and Tesseract: aktujo reads in Rust. It reads the headings and part names of scans drawn for a test: a first
  page in 1.5 s, five pages in 13 s on a developer's computer. OPEN: how well it reads real scans of sheet music, compared
  to Tesseract

## What is needed from kernoid and aktujo

| | What | State |
|---|---|---|
| K1 | the sign-in page with the program's name and logo | done with kernoid 0.12: `Program::brand` |
| K2 | a program that has `/` for itself | done with kernoid 0.12; `/` leads on to the web app all the same |
| K3 | embedding a web app, and a typed client for the browser | done with kernoid 0.12: `kernoid-embed`, `@kernoid/sdk` |
| K4 | asking the programs before an administrator deletes an account, as before a request to erase one | **OPEN**: until then deleting takes away the borrower of printed parts still lent, and can leave a library without an admin |
| A6 | adding many persons to a space at once, as `Workspace::change` changes many documents: one by one, each has the space folded again, and an import took minutes | done with aktujo 0.9: `Organisation::add_all` |
| K5 | compressing answers that are lists; nothing in kernoid or aktujo does | **OPEN**; until then the proxy in front can |
| A7 | synchronising that does not grow with the space: every change woke it, and it asked for the last record of *every* document again | done with aktujo 0.10: `Syncer::written`. Measured with `crates/notenwart/tests/size.rs`: an upload takes 0.06 s among 420 documents, before 1.2 s, and 0.1 s among 1995 |
| A8 | adding a document that nobody needs read: text and OCR of every part repeated those of its source | done with aktujo 0.10: `Adding::skip_reading`. A part is found by its title; its source by the text |
| A9 | adding and removing many persons of a group at once; one by one, each has the space folded again | **OPEN** |
| A10 | since when a document is in the bin, and emptying it after a while | **OPEN**: notenwart keeps a table and a job for it |
| A12 | reading a file that is no document, as `page_png` draws one: before an import nothing is in a space yet | **OPEN**: until then it is a document of a space in memory for as long as it takes |
| A11 | older versions of a document for the staff alone | **OPEN**: see "Files as documents" |
| A14 | answering `Range` for a file of a document: aktujo has it for its own interface, but does not hand it out | **OPEN**: notenwart reads the header itself |
| K6 | leading on into the program after a password was chosen by a link, not to `/app/` | **OPEN** |
| K13 | erasing people again after an old backup was restored: kernoid keeps the list with the originals, but no command of a program with kernoid in it adds to that list | **OPEN**: by hand, see [Running a server]({{ '/operations/' | relative_url }}#restoring) |
| K14 | taking the tokens of kernoid's apps, as its device sign-in gives them, where a program asks for a session (`embedded::Session`): then a terminal can sign in through a browser | **OPEN**: until then `notenwart tui` needs a password |

## Backup

A backup holds PostgreSQL, the originals and **two** keys: kernoid's `encryption.main_key` and aktujo's `key_file`. Without
both, every sheet is lost. The public address cannot be changed after the first start (OPEN in aktujo).

**While the server runs.** An original is stored before the database names it, and removed only after the database has forgotten it.
So `backup.sh` copies the originals, dumps the database, and then copies what came meanwhile: every file the dump names is there,
and one too many does no harm. OPEN: a file that is added and purged for good within these seconds is named by nobody a restored
server would miss, but this was reasoned from the source, not tried.

**The keys are never in a backup.** The script prints them on their own. `restore.sh` checks both against the first 16 digits of a
SHA-256 of each that the backup carries, so a wrong key is told before anything is written. The keys are 32 random bytes, which
nobody can guess from that.

**Into an empty place only.** Restoring over data that is there would mix two libraries or destroy one. If a step fails, what was
restored is taken back.

`scripts/rehearse.py` fills a server with an invented library – parts, markings, loans, a guest link, recordings –, writes down what
every person gets from every address, and compares it after restoring; `scripts/image-check.sh` does all of it with the image.
