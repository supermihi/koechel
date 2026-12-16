-- collection.sqlite, version 3: candidates (D43), layer 2 of D38: recomputed
-- as a whole by every match. Nothing may refer to their IDs across matches.
-- Don't edit this file once released, add a migration.

-- The files as the last match saw them.
CREATE TABLE match_input (
    file     INTEGER PRIMARY KEY REFERENCES file(id),
    size     INTEGER NOT NULL,
    mtime_ns INTEGER NOT NULL
);

-- A set of files, and the releases that fit it.
CREATE TABLE candidate (
    id   INTEGER PRIMARY KEY,
    tier TEXT NOT NULL
);
CREATE TABLE candidate_release (
    id             INTEGER PRIMARY KEY,
    candidate      INTEGER NOT NULL REFERENCES candidate(id),
    tier           TEXT NOT NULL,
    release_mbid   TEXT NOT NULL,
    group_mbid     TEXT NOT NULL,
    title          TEXT NOT NULL,
    artist         TEXT NOT NULL,
    date           TEXT,
    country        TEXT,
    format         TEXT,
    catalog_number TEXT
);
CREATE INDEX candidate_release_candidate ON candidate_release (candidate);
CREATE TABLE candidate_track (
    release        INTEGER NOT NULL REFERENCES candidate_release(id),
    disc           INTEGER NOT NULL,
    position       INTEGER NOT NULL,
    track_mbid     TEXT NOT NULL,
    recording_mbid TEXT NOT NULL,
    title          TEXT NOT NULL,
    length_ms      INTEGER,
    file           INTEGER NOT NULL REFERENCES file(id),
    evidence       TEXT NOT NULL,
    conflict       INTEGER NOT NULL,
    PRIMARY KEY (release, disc, position)
) WITHOUT ROWID;
