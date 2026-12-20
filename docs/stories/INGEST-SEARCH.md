---
title: Search what I added
tags: "#files #projection #ui"
status: partial
summary: Added releases become searchable by fetching them from MusicBrainz and projecting them into the music database.
missing: no acceptance test of the web app itself
---

I add the releases I identified ([INGEST-FILE](INGEST-FILE.md)), one by one or all at once, from the Files page or with `kv release add`. Köchel fetches what it does not have yet from MusicBrainz and projects them into the music database. Afterwards the search finds them, with names in my languages, and each says it is searchable.

Decisions: [D3](../decisions/D3-ingestion-is-two-stages.md), [D38](../decisions/D38-ingestion-of-real-collections.md)

## Acceptance criteria

- On a new home, the search starts and finds nothing.
- Only added releases are in the music database; adding changes what the search finds at once, without restarting the server.
- What is fetched is not fetched again.
- Projecting uses the languages of `collection.yaml`.
