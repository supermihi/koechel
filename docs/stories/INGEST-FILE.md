---
title: Ingest a given file or directory
tags: "#files #ui"
status: partial
summary: Name a file or directory and review the releases it could belong to.
missing: accepting, rejecting and parking a candidate; incomplete releases (tier E); candidates are shown only by `kv match`
---

I name a file or a directory, e.g. a CD I just ripped. Köchel shows the releases it could belong to, with the evidence for each. I pick one (including the edition) and accept it, reject it, or park the files ([INGEST-PARK](INGEST-PARK.md)).

Decisions: [D38](../decisions/D38-ingestion-of-real-collections.md), [D43](../decisions/D43-matching-files-to-releases.md), [D50](../decisions/D50-candidates.md)

## Acceptance criteria

- Candidates may include files outside the given directory, e.g. the other works on the same CD.
- The mapping of each file to a track is visible. Missing tracks are flagged.
- An accepted release is in the collection after the next rebuild, and its tracks lead to their files.
