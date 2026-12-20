-- collection.sqlite: a projection of collection.yaml, the audio files and MB
-- (P4). A database of another version is rebuilt, never migrated
-- (`collection::VERSION`): edit freely, and count the version up.

-- The roots as the rows below know them. Where collection.yaml says otherwise,
-- the files follow it (`collection::reconcile`).
CREATE TABLE root (
    name TEXT PRIMARY KEY,
    path TEXT NOT NULL UNIQUE
);

-- The inventory (D49): every audio file seen in a root, and its tags. A path
-- is absolute and has no symlink in its root part.
CREATE TABLE file (
    id            INTEGER PRIMARY KEY,
    path          TEXT NOT NULL UNIQUE,
    size          INTEGER NOT NULL,
    mtime_ns      INTEGER NOT NULL,
    duration_ms   INTEGER,
    last_seen     INTEGER NOT NULL,  -- unix time of the scan
    missing_since INTEGER,           -- unix time of the scan; NULL: it exists
    error         TEXT               -- why it could not be read
);

-- All textual tags as they are in the file, with the key lowercased and
-- qualified where its format needs it (`txxx:<description>`, `ufid:<owner>`).
CREATE TABLE tag (
    file  INTEGER NOT NULL REFERENCES file(id) ON DELETE CASCADE,
    pos   INTEGER NOT NULL,
    key   TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (file, pos)
) WITHOUT ROWID;

-- What MB calls the releases of the collection, for showing them: written
-- when one is identified, completed by every match.
CREATE TABLE release_name (
    mbid   TEXT PRIMARY KEY,
    title  TEXT NOT NULL,
    artist TEXT NOT NULL
) WITHOUT ROWID;

-- Candidates (D43): recomputed as a whole by every match. Nothing may refer
-- to their IDs across matches.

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
    -- Ground names, comma-separated.
    grounds        TEXT NOT NULL,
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
CREATE TABLE candidate_mb_track (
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
