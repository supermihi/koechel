-- collection.sqlite, version 5: roots have names (D38), the last component of
-- their path, numbered where that repeats. Removing a root deletes its files.
-- Don't edit this file once released, add a migration.

CREATE TABLE root_named (
    name TEXT PRIMARY KEY,
    path TEXT NOT NULL UNIQUE
);
WITH base AS (
    SELECT path, coalesce(nullif(replace(path, rtrim(path, replace(path, '/', '')), ''), ''), 'root') AS name FROM root
)
INSERT INTO root_named (name, path)
SELECT CASE WHEN (SELECT count(*) FROM base b WHERE b.name = base.name) > 1
            THEN name || '-' || (SELECT count(*) FROM base b WHERE b.name = base.name AND b.path <= base.path)
            ELSE name END,
       path
FROM base;
DROP TABLE root;
ALTER TABLE root_named RENAME TO root;
