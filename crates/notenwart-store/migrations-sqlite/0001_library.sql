-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The tables of notenwart on one device (`notenwart local`), in SQLite: those of migrations/ in PostgreSQL, but for what needs
-- other people – guest links, news, single parts for a member, groups of the space.
--
-- Ids are UUIDs (version 4) of 16 bytes, moments are text as in RFC 3339 in UTC with microseconds, days and times of the day
-- text, too; lists and markings are JSON. The collation `folded` is the program's own: it does not tell upper from lower case
-- in any script, where SQLite's knows ASCII alone.

-- An organisation's library: the one space its music is in.
CREATE TABLE libraries (
    organisation      blob NOT NULL PRIMARY KEY,
    space             text NOT NULL UNIQUE,
    -- The group of the space with everyone who looks after the library: new documents are shown to it alone.
    staff             text NOT NULL,
    language          text NOT NULL CHECK (language IN ('en', 'de', 'pl')),
    -- Pupils are often minors: the organisation decides whether pictures of people are shown.
    pictures          integer NOT NULL DEFAULT 1,
    -- Steps of setting up that admins tick off themselves; the others are seen from the data.
    steps_done        text NOT NULL DEFAULT '[]',
    created_at        text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now'))
);

-- Instruments, as the organisation names and orders them.

CREATE TABLE instrument_families (
    id            blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    organisation  blob NOT NULL REFERENCES libraries ON DELETE CASCADE,
    name          text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    sort          integer NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX instrument_families_name ON instrument_families (organisation, name COLLATE folded);

CREATE TABLE instruments (
    id             blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    organisation   blob NOT NULL REFERENCES libraries ON DELETE CASCADE,
    -- A family with instruments stays; without an action, so that a library can go as a whole.
    family         blob NOT NULL REFERENCES instrument_families,
    name           text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    transposition  text,
    aliases        text NOT NULL DEFAULT '[]',
    sort           integer NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX instruments_name ON instruments (organisation, name COLLATE folded);
CREATE INDEX instruments_family ON instruments (family);

-- Works and their files.

CREATE TABLE works (
    id                blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    organisation      blob NOT NULL REFERENCES libraries ON DELETE CASCADE,
    title             text NOT NULL CHECK (length(title) BETWEEN 1 AND 300),
    composer          text,
    arranger          text,
    lyricist          text,
    publisher         text,
    instrumentation   text,
    difficulty        integer CHECK (difficulty BETWEEN 1 AND 6),
    duration_seconds  integer CHECK (duration_seconds >= 0),
    -- Where it was bought, under which licence.
    source            text,
    notes             text,
    tags              text NOT NULL DEFAULT '[]',
    -- Its number at the performing rights society.
    society_number    text,
    -- Where its paper is.
    archive_location  text,
    created_at        text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
    updated_at        text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now'))
);
CREATE INDEX works_title ON works (organisation, title COLLATE folded);

-- A PDF as it was uploaded.
CREATE TABLE sources (
    id          blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    work        blob NOT NULL REFERENCES works ON DELETE CASCADE,
    -- The same file for two works is one document: aktujo keeps the same bytes once in a space.
    document    text NOT NULL,
    file_name   text NOT NULL,
    -- The same file is refused twice for a work.
    sha256      blob NOT NULL CHECK (length(sha256) = 32),
    pages       integer NOT NULL CHECK (pages > 0),
    created_at  text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
    UNIQUE (work, sha256)
);
CREATE INDEX sources_document ON sources (document);

-- Pages of a source in reading order, rendered into a document of their own.
CREATE TABLE parts (
    id          blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    work        blob NOT NULL REFERENCES works ON DELETE CASCADE,
    source      blob NOT NULL REFERENCES sources ON DELETE CASCADE,
    document    text NOT NULL UNIQUE,
    label       text NOT NULL CHECK (length(label) BETWEEN 1 AND 120),
    instrument  blob REFERENCES instruments ON DELETE SET NULL,
    number      integer CHECK (number >= 1),
    pages       text NOT NULL CHECK (json_array_length(pages) > 0),
    created_at  text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
    -- When it was last rendered: copies on devices compare it.
    updated_at  text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now'))
);
CREATE INDEX parts_work ON parts (work);
CREATE INDEX parts_source ON parts (source);
CREATE INDEX parts_instrument ON parts (instrument);

CREATE TABLE recordings (
    id                blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    work              blob NOT NULL REFERENCES works ON DELETE CASCADE,
    -- The same file for two works is one document.
    document          text NOT NULL,
    title             text NOT NULL CHECK (length(title) BETWEEN 1 AND 120),
    -- The whole work, or one part or voice to practise with.
    kind              text NOT NULL CHECK (kind IN ('full', 'practice')),
    origin            text NOT NULL CHECK (origin IN ('recorded', 'generated')),
    -- Of a practice recording: its part, or an instrument and number (a choir's score has all voices in one part).
    part              blob REFERENCES parts ON DELETE SET NULL,
    instrument        blob REFERENCES instruments ON DELETE SET NULL,
    number            integer CHECK (number >= 1),
    media_type        text NOT NULL,
    sha256            blob NOT NULL CHECK (length(sha256) = 32),
    duration_seconds  real CHECK (duration_seconds >= 0),
    created_by        blob,
    created_at        text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
    UNIQUE (work, sha256)
);
CREATE INDEX recordings_document ON recordings (document);
CREATE INDEX recordings_part ON recordings (part);
CREATE INDEX recordings_instrument ON recordings (instrument);
CREATE INDEX recordings_created_by ON recordings (created_by);

-- Ensembles.

CREATE TABLE ensembles (
    id            blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    organisation  blob NOT NULL REFERENCES libraries ON DELETE CASCADE,
    name          text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    description   text,
    -- An emoji on a colour, unless there is a logo.
    symbol        text CHECK (length(symbol) BETWEEN 1 AND 16),
    colour        text CHECK (colour GLOB '#[0-9a-fA-F][0-9a-fA-F][0-9a-fA-F][0-9a-fA-F][0-9a-fA-F][0-9a-fA-F]'),
    created_at    text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now'))
);
CREATE UNIQUE INDEX ensembles_name ON ensembles (organisation, name COLLATE folded);

-- Small pictures that say nothing about a person: here and not in the space, whose documents are music.

CREATE TABLE logos (
    organisation  blob NOT NULL REFERENCES libraries ON DELETE CASCADE,
    -- None: the library's own.
    ensemble      blob REFERENCES ensembles ON DELETE CASCADE,
    media_type    text NOT NULL,
    bytes         blob NOT NULL CHECK (length(bytes) <= 1048576),
    -- Another picture, another version: its address may be kept for good.
    version       text NOT NULL
);
CREATE UNIQUE INDEX logos_of ON logos (organisation, coalesce(ensemble, x''));

CREATE TABLE ensemble_members (
    ensemble    blob NOT NULL REFERENCES ensembles ON DELETE CASCADE,
    account     blob NOT NULL,
    leads       integer NOT NULL DEFAULT 0,
    created_at  text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
    PRIMARY KEY (ensemble, account)
);
CREATE INDEX ensemble_members_account ON ensemble_members (account);

-- What a member plays there; without a number, every part of the instrument.
CREATE TABLE ensemble_member_plays (
    ensemble    blob NOT NULL,
    account     blob NOT NULL,
    instrument  blob NOT NULL REFERENCES instruments ON DELETE CASCADE,
    number      integer CHECK (number >= 1),
    FOREIGN KEY (ensemble, account) REFERENCES ensemble_members ON DELETE CASCADE
);
CREATE UNIQUE INDEX ensemble_member_plays_once ON ensemble_member_plays (ensemble, account, instrument, coalesce(number, 0));
CREATE INDEX ensemble_member_plays_instrument ON ensemble_member_plays (instrument);

CREATE TABLE ensemble_works (
    ensemble  blob NOT NULL REFERENCES ensembles ON DELETE CASCADE,
    work      blob NOT NULL REFERENCES works ON DELETE CASCADE,
    added_at  text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
    PRIMARY KEY (ensemble, work)
);
CREATE INDEX ensemble_works_work ON ensemble_works (work);

-- Who sees which part through which ensemble, as on a server; nobody is granted single parts here.
CREATE VIEW visible_parts AS
SELECT m.account, m.ensemble, p.work, p.id AS part, m.leads,
       EXISTS (SELECT 1 FROM ensemble_member_plays o
               WHERE o.ensemble = m.ensemble AND o.account = m.account AND o.instrument = p.instrument
                 AND (o.number IS NULL OR p.number IS NULL OR o.number = p.number)) AS plays
FROM ensemble_members m
     JOIN ensemble_works e ON e.ensemble = m.ensemble
     JOIN parts p ON p.work = e.work;

-- Documents nothing here names any more: they go into the bin of the space, and after a while for good.
CREATE TABLE binned (
    document      text NOT NULL PRIMARY KEY,
    organisation  blob NOT NULL REFERENCES libraries ON DELETE CASCADE,
    -- Whether it was put there. Taken out again in aktujo, it stays out.
    is_there      integer NOT NULL DEFAULT 0,
    since         text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now'))
);
CREATE INDEX binned_organisation ON binned (organisation, since);

-- Programmes.

CREATE TABLE programmes (
    id          blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    ensemble    blob NOT NULL REFERENCES ensembles ON DELETE CASCADE,
    name        text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
    date        text,
    start_time  text,
    venue       text,
    notes       text,
    created_at  text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
    UNIQUE (id, ensemble)
);
CREATE INDEX programmes_ensemble ON programmes (ensemble, date);

-- A work, or a break with a label (interval, speech), in one order. The works are the ensemble's: one it no longer plays
-- leaves its programmes.
CREATE TABLE programme_items (
    id                blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    programme         blob NOT NULL,
    ensemble          blob NOT NULL,
    position          integer NOT NULL,
    work              blob,
    label             text CHECK (length(label) BETWEEN 1 AND 120),
    -- Of a break; a work has its own.
    duration_seconds  integer CHECK (duration_seconds BETWEEN 0 AND 86400),
    note              text,
    CHECK ((work IS NULL) <> (label IS NULL)),
    CHECK (work IS NULL OR duration_seconds IS NULL),
    FOREIGN KEY (programme, ensemble) REFERENCES programmes (id, ensemble) ON DELETE CASCADE,
    FOREIGN KEY (ensemble, work) REFERENCES ensemble_works ON DELETE CASCADE,
    UNIQUE (programme, position),
    UNIQUE (programme, work)
);
CREATE INDEX programme_items_work ON programme_items (ensemble, work);

-- Markings: strokes by page, in coordinates of the page.

CREATE TABLE annotations (
    account     blob NOT NULL,
    part        blob NOT NULL REFERENCES parts ON DELETE CASCADE,
    pages       text NOT NULL DEFAULT '{}',
    updated_at  text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
    PRIMARY KEY (account, part)
);
CREATE INDEX annotations_part ON annotations (part);

-- Those of an ensemble's leaders for everyone who plays the part there.
CREATE TABLE shared_annotations (
    ensemble     blob NOT NULL REFERENCES ensembles ON DELETE CASCADE,
    part         blob NOT NULL REFERENCES parts ON DELETE CASCADE,
    pages        text NOT NULL DEFAULT '{}',
    updated_by   blob,
    updated_at   text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now')),
    -- Players hear of changes now and then, not after every stroke.
    notified_at  text,
    PRIMARY KEY (ensemble, part)
);
CREATE INDEX shared_annotations_part ON shared_annotations (part);
CREATE INDEX shared_annotations_updated_by ON shared_annotations (updated_by);

-- Printed parts lent.
CREATE TABLE loans (
    id                   blob NOT NULL PRIMARY KEY DEFAULT (unhex(hex(randomblob(6)) || '4' || substr(hex(randomblob(2)), 2) || substr('89AB', 1 + abs(random() % 4), 1)
                       || substr(hex(randomblob(2)), 2) || hex(randomblob(6)))),
    organisation         blob NOT NULL REFERENCES libraries ON DELETE CASCADE,
    work                 blob NOT NULL REFERENCES works ON DELETE CASCADE,
    -- As written: "Trompete 2", "complete set".
    item                 text NOT NULL CHECK (length(item) BETWEEN 1 AND 120),
    quantity             integer NOT NULL DEFAULT 1 CHECK (quantity BETWEEN 1 AND 999),
    -- An account of the organisation, or someone else; the name is the one written then.
    borrower             blob,
    borrower_name        text NOT NULL CHECK (length(borrower_name) BETWEEN 1 AND 120),
    lent_on              text NOT NULL DEFAULT (date('now', 'localtime')),
    due_on               text,
    returned_on          text,
    note                 text,
    reminded_at          text,
    overdue_reminded_at  text,
    created_at           text NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%f000Z', 'now'))
);
CREATE INDEX loans_open ON loans (organisation) WHERE returned_on IS NULL;
CREATE INDEX loans_work ON loans (work);
CREATE INDEX loans_borrower ON loans (borrower);

-- The one person of this device, and what stands for their organisation above: both made by chance, once.
CREATE TABLE device (
    only          integer NOT NULL PRIMARY KEY CHECK (only = 1),
    organisation  blob NOT NULL,
    person        blob NOT NULL,
    name          text NOT NULL CHECK (length(name) BETWEEN 1 AND 120)
);
