---
title: Ingest a given file or directory
tags: "#files #ui"
status: partial
summary: Name a file or directory and match it to the release it belongs to.
missing: choosing another file for an MB track; an added release's tracks do not lead to their files; parking from a candidate; naming a file or directory in the web app (it shows a directory's candidates); incomplete releases (a strength "partial")
---

I name a file or a directory, e.g. a CD I just ripped. Köchel shows the releases it could belong to, with the evidence for each. I pick one, including the edition, and so identify the files, or I park the files ([INGEST-PARK](INGEST-PARK.md)), e.g. when none of them is right.

Decisions: [D38](../decisions/D38-ingestion-of-real-collections.md), [D43](../decisions/D43-matching-files-to-releases.md)

## Acceptance criteria

- Candidates may include files outside the given directory, e.g. the other works on the same CD.
- The mapping of each file to a track is visible. Missing tracks are flagged.
- Identified files are proposed for no other release.
- An identified release enters the music database only when added ([INGEST-DIFF](INGEST-DIFF.md)); then its tracks lead to their files, e.g. to play them ([PLAY](PLAY.md)).
