---
title: Search what I approved
tags: "#files #projection #ui"
status: partial
summary: Approved releases become searchable by fetching them from MusicBrainz and projecting them into the music database.
missing: no acceptance test of the web app itself
---

I approve the releases I matched ([INGEST-FILE](INGEST-FILE.md)), one by one or all at once. Then I fetch them from MusicBrainz and project them into the music database, as two steps I start from the Files page or with `kv fetch` and `kv project`. Afterwards the search finds them, with names in my languages.

Decisions: [D3](../decisions/D3-ingestion-is-two-stages.md), [D38](../decisions/D38-ingestion-of-real-collections.md)

## Acceptance criteria

- On a new home, the search starts and finds nothing.
- Fetching does not change what the search finds; projecting does, at once, without restarting the server.
- Projecting uses the languages of `collection.yaml`.
