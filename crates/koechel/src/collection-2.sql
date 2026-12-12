-- collection.sqlite, version 2: parking (D51) replaces exclusions. Don't edit
-- this file once released, add a migration.

-- The user's marks. The mark on the nearest ancestor of a path, or on itself,
-- tells whether it is parked. A path needs no file, and marks outlive files.
CREATE TABLE park (
    path   TEXT PRIMARY KEY,
    parked INTEGER NOT NULL,  -- 0: unparked although an ancestor is parked
    note   TEXT,
    since  INTEGER NOT NULL   -- unix time
);
INSERT INTO park (path, parked, since) SELECT path, 1, unixepoch() FROM exclusion;
DROP TABLE exclusion;
