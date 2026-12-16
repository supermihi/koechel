-- Köchel database, rebuilt from scratch by every projection
-- (D3). Data model: docs/reference/data-model.md.

CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);

-- Source layer -------------------------------------------------------------

CREATE TABLE artist (
    id           TEXT PRIMARY KEY,
    kind         TEXT NOT NULL CHECK (kind IN ('person', 'group', 'orchestra', 'choir', 'other')),
    display_name TEXT NOT NULL
);

CREATE TABLE work (
    id           TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    -- Known by its composer, as classical works are (data model, *Recordings*).
    composer_first INTEGER NOT NULL DEFAULT 0
);

-- Every searchable name of an artist or work (D8), and the own
-- names of results: album and owned release titles, track names of
-- work-less recordings.
CREATE TABLE name (
    entity_kind TEXT NOT NULL CHECK (entity_kind IN ('artist', 'work', 'album', 'recording')),
    entity_id   TEXT NOT NULL,
    name        TEXT NOT NULL,
    PRIMARY KEY (entity_kind, entity_id, name)
);

-- Full-text index over `name` (D8): word-prefix matching, case- and
-- diacritic-insensitive. `norm` is the name after `project::fold`.
CREATE VIRTUAL TABLE name_fts USING fts5(
    norm,
    entity_kind UNINDEXED,
    entity_id UNINDEXED,
    tokenize = 'unicode61 remove_diacritics 2'
);

-- MB `parts` links between works in the snapshot.
CREATE TABLE work_part (
    parent TEXT NOT NULL REFERENCES work(id),
    child  TEXT NOT NULL REFERENCES work(id),
    kind   TEXT NOT NULL CHECK (kind IN ('movement', 'collection', 'plain')),
    PRIMARY KEY (parent, child)
);

-- Reflexive-transitive closure over all `parts` links. `relative_name` is
-- the descendant's display name as seen from the ancestor ("I. Allegro ma
-- non tanto" under the concerto, D12); NULL for the work itself.
CREATE TABLE work_closure (
    ancestor      TEXT NOT NULL REFERENCES work(id),
    descendant    TEXT NOT NULL REFERENCES work(id),
    depth         INTEGER NOT NULL,
    relative_name TEXT,
    PRIMARY KEY (ancestor, descendant)
);

-- Album = MB release group of an owned release.
CREATE TABLE album (
    id            TEXT PRIMARY KEY,
    title         TEXT NOT NULL,
    year          INTEGER,
    artist_credit TEXT NOT NULL,
    -- Id of its front cover in the Cover Art Archive (D55).
    cover         INTEGER
);

-- The artists of an album's artist credit, in its order, except Various
-- Artists and [unknown].
CREATE TABLE album_artist (
    album  TEXT NOT NULL REFERENCES album(id),
    artist TEXT NOT NULL REFERENCES artist(id),
    ord    INTEGER NOT NULL,
    PRIMARY KEY (album, artist)
);

-- Product = owned MB release, always owned as a whole (D38).
CREATE TABLE release (
    id    TEXT PRIMARY KEY,
    album TEXT NOT NULL REFERENCES album(id),
    title TEXT NOT NULL,
    date  TEXT
);

CREATE TABLE track (
    id        TEXT PRIMARY KEY,
    name      TEXT NOT NULL,
    length_ms INTEGER,
    year      INTEGER
);

CREATE TABLE track_work (
    track TEXT NOT NULL REFERENCES track(id),
    work      TEXT NOT NULL REFERENCES work(id),
    partial   INTEGER NOT NULL,
    live      INTEGER NOT NULL,
    PRIMARY KEY (track, work)
);

CREATE TABLE mb_track (
    id        TEXT PRIMARY KEY,
    release   TEXT NOT NULL REFERENCES release(id),
    disc      INTEGER NOT NULL,
    position  INTEGER NOT NULL,
    track TEXT NOT NULL REFERENCES track(id),
    title     TEXT NOT NULL,
    length_ms INTEGER
);

-- Derived layer --------------------------------------------------------------

-- Every track belongs to exactly one recording (D12). `work` is the
-- root work; NULL for tracks without (a single) work.
CREATE TABLE recording (
    id        TEXT PRIMARY KEY,
    work      TEXT REFERENCES work(id),
    year      INTEGER,
    length_ms INTEGER
);

CREATE TABLE recording_track (
    recording TEXT NOT NULL REFERENCES recording(id),
    track   TEXT NOT NULL UNIQUE REFERENCES track(id),
    ord         INTEGER NOT NULL,
    PRIMARY KEY (recording, track)
);

-- One credit table for works and recordings (D32); roles are a closed set. A
-- recording's credits are inserted in display order (D32; see *Credits* in
-- docs/reference/data-model.md); readers order by rowid. An artist has one
-- row per role and instrument, or one with a NULL instrument if none. UNIQUE
-- does not deduplicate rows with a NULL instrument (NULLs are distinct), so
-- readers deduplicate.
CREATE TABLE credit (
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('work', 'recording')),
    subject_id   TEXT NOT NULL,
    artist       TEXT NOT NULL REFERENCES artist(id),
    role         TEXT NOT NULL CHECK (role IN
                   ('composer', 'lyricist', 'conductor', 'ensemble', 'soloist', 'performer', 'side')),
    instrument   TEXT,
    UNIQUE (subject_kind, subject_id, artist, role, instrument)
);

CREATE INDEX credit_by_artist ON credit (artist);

-- Query bridge ---------------------------------------------------------------

-- A qualifying path leads from the term's entity to the result (D15). Pills
-- are artists, works and albums; recordings are terms only for free words
-- matching their own name.
CREATE TABLE path (
    result_kind TEXT NOT NULL CHECK (result_kind IN ('recording', 'album')),
    result_id   TEXT NOT NULL,
    term_kind   TEXT NOT NULL CHECK (term_kind IN ('artist', 'work', 'album', 'recording')),
    term_id     TEXT NOT NULL,
    PRIMARY KEY (result_kind, result_id, term_kind, term_id)
);
CREATE INDEX path_by_term ON path (term_kind, term_id, result_kind);

-- All results.
CREATE VIEW result (kind, id) AS
    SELECT 'recording', id FROM recording
    UNION ALL SELECT 'album', id FROM album;
