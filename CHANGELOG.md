
# Changelog

Every user-visible change gets a line under `## [Unreleased]`; a release turns
that section into the version's.

## [Unreleased]

## [0.3.0] – 2027-01-02

notenwart also runs on one computer, without a server. On aktujo 0.11.2 and kernoid 0.13.3, as 0.2.2. An update is recommended to
everyone with a server. **Upgrading a server from 0.2.0 or later:** make a backup, stop the old version and start the new one;
nothing has to be set. After 0.2.2 the tables stay as they are, so 0.2.2 can be started on them again.

- **Security:** on a server, access that was taken away could come back for a moment, in 0.2.0 to 0.2.2. Who deleted something,
  took back a part or a place in an ensemble, or moved a file to another work just while notenwart brought aktujo's interface in
  step with its tables, had the state before written there: whoever had been given the file could open it in aktujo's interface
  until the next time, mostly a moment later, at worst until that worked again. notenwart's own pages did not show it. Nobody from
  outside was given anything, and no guest.
- **Security:** everyone with the role *leader* got more from the server's interface than notenwart shows them, in 0.2.0 to 0.2.2:
  the pictures and addresses of all accounts of the organisation that have a picture, even without leading an ensemble, as long as
  pictures are shown, which is the default. The library staff got those of accounts outside the library, too. Members and guests
  got none of it. Now leaders get the pictures of those in the ensembles they lead, without addresses, and the staff those of
  everyone in the library.
- **On one computer, without a server:** `notenwart local` runs a library for one person, without Docker, PostgreSQL, settings or
  an account. It shows a link that opens the web app on this computer; nothing else gets an answer. Tables and files are encrypted,
  with the key in the key store of the system ([guide](https://notenwart.dev/guide/local/)).
- **Packages to download** for macOS (Apple silicon), Windows (x86-64) and Linux (x86-64, ARM64), each with a checksum and a signed
  statement of where it was built. Apple and Microsoft have not signed them: both systems warn at the first start.
  `notenwart tui` does not run on Windows yet.
- On one computer, notenwart copies its tables before a newer version changes them, encrypted as they are; the newest three
  copies stay.
- **A library can move:** *Settings* → *Export the library* on one computer gives everything as one file, which is also the
  backup; *Import a library* reads it in on a server or another computer, into a library without works and ensembles.
- The container image's tag `latest` is the newest release; it had stayed at 0.1.0.
- A server that loses its hold on the database, for instance because the disk is far too slow, ends with an error, no longer as if
  it had been told to stop. Under systemd set `Restart=on-failure` ([operations](https://notenwart.dev/operations/)).

## [0.2.2] – 2027-01-01

On aktujo 0.11.2 and kernoid 0.13.3. An update is recommended to everyone. **Upgrading from 0.2.1:** make a backup, stop the old
version and start the new one; it updates its tables itself, and nothing has to be set. The way back is the backup.

- **Security:** a link made with aktujo's API that does not allow downloading gave every file to be shown in the browser; an HTML or
  SVG file could make the guest's browser connect to another server. It is fixed in aktujo 0.11.2
  ([GHSA-975w-cmf8-h365](https://github.com/aktujo/aktujo/security/advisories/GHSA-975w-cmf8-h365), severity low) and concerns
  notenwart 0.2.0 and 0.2.1. notenwart's own guest links show parts only and are not affected.
- **Such a link now shows PDFs and pictures** (PNG, JPEG, WebP, GIF). Any other file, a recording for instance, is named there, with
  a note, but not given; for those, make a link that allows downloading.

## [0.2.1] – 2026-12-31

On kernoid 0.13.2 and aktujo 0.11.0. **Upgrading from 0.2.0:** make a backup, stop the old version and start the new one; it
updates its tables itself, and nothing has to be set. The way back is the backup. What changes in what notenwart stands on is
in the changelogs of [kernoid](https://github.com/kernoid/kernoid/blob/main/CHANGELOG.md) and
[aktujo](https://github.com/aktujo/aktujo/blob/main/CHANGELOG.md).

- Parts are shown in Firefox on 32-bit ARM, too, as on older Android e-ink tablets: browsers without WebAssembly's vectors get a
  build of the PDF renderer without them. All others keep the faster one. Found and first fixed by Emil
  ([#3](https://github.com/notenwart/notenwart/pull/3)). OPEN: this version has not been tried on such a tablet yet.
- Parts kept on the device are shown offline in Firefox 139 on such a tablet, too, and further parts open a little faster: the
  PDF renderer is fetched and compiled once, by the page. By Emil, too ([#3](https://github.com/notenwart/notenwart/pull/3)).
- "Keep on this device" fetches the parts at once in Firefox, too. It waited until one had answered whether notenwart may store
  data permanently; whoever overlooked the question had nothing on the device until they opened notenwart again.
- The PDF renderer is kernoid's, `@kernoid/pdf`, the same as in kernoid's apps: it shows more of what is in a PDF.
- **Polish**, by Emil ([#4](https://github.com/notenwart/notenwart/pull/4)): the web app, the built-in instruments, tables of
  people, `notenwart tui` and the user guide. What comes from kernoid is in English or German until kernoid speaks Polish:
  signing in, the account's pages, and also notices – notenwart has them in Polish, but kernoid chooses their language.
- The web app takes the first of the browser's languages that it has, no longer German wherever German is among them.

## [0.2.0] – 2026-12-28

notenwart is rebuilt on kernoid (accounts, sign-in) and aktujo (documents). **The data of 0.1.0 cannot be taken over:** a
server is set up anew, in a database of its own. Why, and what is still open, is in
`docs/rfc/0001-on-kernoid-and-aktujo.md`.

- One program with kernoid and aktujo in it. Settings are a file, `notenwart.toml`, instead of environment variables;
  `notenwart set-up` makes the organisation and its administrator, `notenwart serve` runs the server.
- Signing in is kernoid's: password, passkeys, sessions and one's own data are at `/app/`. notenwart sends no mail for
  it; whoever adds people hands them a link, valid once and for a day.
- The web app is at `/notenwart/`, the API at `/notenwart/api/v1` with new names; the role `librarian` is `library`.
  The page to sign in, one's account and the mail carry notenwart's name, logo and colours.
- People and roles and the import of people from a CSV file work. An admin makes accounts for new people without being an
  administrator of the server.
- The library works for its staff: works with search, tags and suggestions, upload of PDFs, splitting them into parts,
  instruments and their families, ensembles with members and works.
- "My music" lists the parts for what one plays, to open and to download. Whoever looks after an ensemble gives a member
  single parts besides.
- Leaders look after the members and works of their ensembles and see these works in full, with the uploaded files. **They
  do not see the rest of the library any more.**
- Who sees a part is enforced a second time by aktujo, also in its own interface: leaving an ensemble, playing something
  else or a work leaving the repertoire takes it away there as well.
- Several people are changed at once: into an ensemble with an instrument, out of one, their role, out of the library – all
  of them or none. Links to choose a password come as a file. Members without an ensemble are selected with one click;
  who has not signed in for a year is not known any more.
- Programmes are back: works and breaks in one order with start times, the running order for printing, and the set list
  for a performing rights society as print and CSV. Under "My music" only those still to come are listed; past ones stay
  with the ensemble.
- Writing on parts is back: pens and a highlighter, for oneself or, by whoever leads, for everyone who plays the part. It works
  without a connection. What two devices or two leaders write at the same time stays, both of it; before, the last one won.
  A pen writes while the hand rests on the screen, and one writes zoomed in. "Print / PDF" has the markings on it.
- Loans of printed parts are back: the staff write down who has what until when. Whoever has an account here is told the day
  before, and once more when it is late – in the app, as push or by mail, as they chose for their account.
- The system page is back, for admins: the steps of setting a library up, what the server can do and how much is in the library,
  and a notice to oneself to try whether they arrive. Whether mail is sent is a setting of kernoid's.
- Everyone gets an archive of their data, or asks for its deletion, in their account; for others an administrator of the
  organisation does, who also sees what was deleted when.
- Notices are back: whoever plays them hears of new parts and of what leaders wrote on theirs, everyone in an ensemble of new
  and changed programmes. What happens within a few minutes is one notice. Each person chooses in their account how they come:
  in the app, as push or by mail. The bell in the menu counts them. On a server without https – to try notenwart – they have no links.
- Guest links are back: whoever leads an ensemble, or the staff, give someone without an account chosen parts of its works until
  a day, in the viewer and as PDF. A link shows a part only as long as the ensemble plays its work, can be stopped at any time, and
  whoever made it is told the day before it ends. Its secret stays out of addresses and logs, and an address that tries
  links that do not work is stopped for a while.
- Recordings are back: whoever sees a part of a work hears them, in the viewer while playing or on the page of the work, slower or
  faster at the same pitch, with a passage repeated from A to B. The staff and whoever leads an ensemble that plays the work add
  them.
- Logos are back, for the library and for ensembles, with a symbol on a colour as the smaller way. People choose their
  picture with their account; an admin decides under "Settings" whether the library shows them.
- Members do not learn who else is in the library, whichever interface they ask: aktujo's list of members and kernoid's list
  of pictures with addresses are closed to them.
- The viewer is back: full screen, half-page turns, two pages side by side, pedals and keys, the next piece after the last
  page. Zooming in with two fingers is new, and sharp. Pages are drawn by hayro, in Rust.
- Parts are kept on the device again for playing without a connection, for each ensemble one chooses. What one does not see
  any more goes at the next contact with the server, everything on signing out. A browser that used 0.1.0 at the same
  address lets go of its old app and what that kept by itself.
- What is deleted stays in the bin for 30 days and is then gone for good.
- A folder or a ZIP of sheet music is imported again, with everything to check before anything is uploaded. ZIPs of any size
  work: only the file being uploaded is unpacked.
- "Recognise from contents" and "Recognise parts" are back, for scans too and without programs to install beside
  notenwart. The optional AI is in the settings under `[notenwart.ai]`.
- Pages to split are drawn at the server, no longer in the browser. PDFs are read and drawn in processes of their own: one
  made to break its reader breaks nothing else.
- A PDF may have at most 200 MiB, or what `notenwart.largest_upload` in the settings says, up to 256.
- The crates are on crates.io: `cargo install --locked notenwart` builds the program, the web app in it.
- `notenwart migrate` is gone: `serve` makes and updates the tables.
- `notenwart tui`, the interface for the terminal, is a client of the API now: one signs in with one's account, with a password and,
  if the account has one, a code, and has its rights – beside the running server or from another computer (`--server`). Overview
  with the steps of setting up, people, ensembles and works as before; members see their own music. It speaks German and
  English. A role changes only once it is confirmed, and links to choose a password are shown whole, to copy.
- The container image `ghcr.io/notenwart/notenwart`, for x86-64 and ARM64, runs without rights on a file system it can only read,
  and Docker sees with `notenwart healthcheck` whether it works. `deploy/compose.yaml` has it with PostgreSQL 18 and, if wanted,
  Caddy for HTTPS.
- Backup and restore are new: `deploy/backup.sh` works while the server runs and leaves both keys out, to be kept apart;
  `deploy/restore.sh` restores into an empty place only, and says which key is missing or wrong before it writes anything.
- `notenwart licenses` prints the licences of what others made and is in the program; the web app links to its own at the end of
  every page.
- `notenwart set-up` says so if the folder for the key is missing, before it makes anything.
- The user guide in English and German is written anew, and there is a reference of all settings.
- Adding files stays fast however many there are: 0.1 seconds each among 2000. Parts are not read again, since their source
  was; search still finds them by their source and by what they are called.

## [0.1.0] – 2026-10-29

First public release.

- Library: works with details (composer, arranger, lyricist, publisher, work number, duration, tags, place in the
  paper archive), PDF upload to S3-compatible storage or a local directory, splitting PDFs into parts; search and
  tables with sorting, columns, filters and bulk actions.
- Import a whole folder of sheet music (a Google Drive download as ZIP, a ZIP or a folder), with "Recognise from
  contents" reading title, composer, arranger, publisher and part from the first page of each PDF – digital ones
  and scans (OCR); "Recognise parts" splits a PDF with all parts. Operators can add an external AI (Anthropic or any
  OpenAI-compatible API, also local); it is off unless configured.
- People and roles (admin, librarian, leader, member): sign-in with password, one-time links or single sign-on
  (OpenID Connect), invitations, import from a CSV, avatars.
- Ensembles with members, their instruments and part numbers, and works; "My music" lists one's parts; single
  parts for one member; each organisation's own instrument catalogue.
- Full-screen viewer with half-page turns, two pages side by side and page-turner pedals; parts kept on the device
  for playing offline; personal annotations and shared markings by leaders; printing with annotations.
- Programmes with start time, venue, breaks, durations and a printable running order; set list for the GEMA (or
  another performing rights society) as print and CSV.
- Paper archive: loans of printed parts with due dates and reminders.
- Recordings for works and parts, played in the viewer slower or faster, with A–B repeat.
- Guest links for substitutes, notifications in the app and by email, a system page with a setup checklist.
- Data protection: data export per person, deletion record, selecting former members.
- The web app speaks German and English; emails follow `NOTENWART_LANGUAGE`.
- Running a server: container image `ghcr.io/notenwart/notenwart`, `deploy/compose.yaml` with optional Caddy for
  HTTPS, backup and restore scripts; documentation site for notenwart.dev with a user guide in English and German.
