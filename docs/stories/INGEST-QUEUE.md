---
title: Work through the unresolved files
tags: "#files #ui"
status: planned
summary: A queue of inferred releases, best evidence first, each signed off by hand.
missing:
---

I work through my collection over many sessions. Köchel proposes releases, those with the best evidence first, and I match each to the release it is, or park its files. Matched releases wait for my approval ([INGEST-DIFF](INGEST-DIFF.md)).

Decisions: [D38](../decisions/D38-ingestion-of-real-collections.md), [D43](../decisions/D43-matching-files-to-releases.md)

## Acceptance criteria

- Nothing is matched or approved without my signoff. A match can be confirmed for several releases at once.
- Decisions survive restarts, scans, re-matching and rebuilds. Parked files are proposed for nothing until unparked.
- Matching is the same as in [INGEST-FILE](INGEST-FILE.md).
