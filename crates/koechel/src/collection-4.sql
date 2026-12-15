-- collection.sqlite, version 4: MB terms are prefixed (D52). Don't edit this
-- file once released, add a migration.

ALTER TABLE candidate_track RENAME TO candidate_mb_track;
UPDATE candidate_mb_track SET evidence = 'mb_' || evidence WHERE evidence IN ('track', 'recording');
