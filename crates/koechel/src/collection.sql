-- collection.sqlite, version 1: the inventory (D38, D49). Holds user data: it
-- is migrated (`collection::MIGRATIONS`), never rebuilt. Don't edit this file
-- once released, add a migration.

CREATE TABLE root (path TEXT PRIMARY KEY);
CREATE TABLE exclusion (path TEXT PRIMARY KEY);

-- Every audio file ever seen. Rows are never deleted: reviews will refer to
-- them. A path is absolute and has no symlink in its root part.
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
