---
title: Work through the unresolved files
tags: "#files #ui"
status: planned
summary: A queue of inferred releases, best evidence first, each signed off by hand.
missing:
---

I work through my collection over many sessions. Köchel proposes releases, those with the best evidence first, and I identify the release each is, or park its files. Identified releases wait until I add them ([INGEST-DIFF](INGEST-DIFF.md)).

Decisions: [D38](../decisions/D38-ingestion-of-real-collections.md), [D43](../decisions/D43-matching-files-to-releases.md)

## Acceptance criteria

- Nothing is identified or added without my signoff. Several releases can be identified at once.
- Decisions survive restarts, scans, re-matching and rebuilds. Parked files are proposed for nothing until unparked.
- Matching is the same as in [INGEST-FILE](INGEST-FILE.md).
