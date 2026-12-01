---
title: Ingestion of real collections
tags: "#files"
status: accepted
summary: A durable collection database holds files, candidates and manual review decisions; kv.sqlite stays a projection.
---

**Context:** A large collection of audio files has to be mapped to MB releases, step by step, over a long time. The result is user data, whereas `kv.sqlite` is rebuilt from scratch (D3).

**Choice:** A separate database `collection.sqlite` with three layers:
1. *Inventory*, what is on disk: path, content hash of the audio, duration, tags. A repeatable scan; files are never written to.
2. *Candidates*, what it could be: a set of files ↔ one MB release, with a file → track mapping. Recomputable (D43).
3. *Review*, what the user decided: accepted releases with their mapping, rejected candidates, files set aside, flags. Irreplaceable, so its schema is migrated, never rebuilt.

- The accepted releases are the user truth (D4). Whether a file is resolved is derived from the review, not stored.
- The user reviews every candidate by hand, and picks the edition if several fit; a default is suggested.
- An accepted file links to a track by track MBID, with release, disc, position and recording as fallback when MB changes. Through this link a track in `kv.sqlite` finds its file, for playback.
- Both databases live in `~/.local/share/koechel/`; `KOECHEL_COLLECTION` overrides the path of `collection.sqlite`, `KOECHEL_DB` that of the other (D26).
- Files under excluded directories are out of scope; in the first collection these are children's records and audiobooks.

**Rejected:** tables in `kv.sqlite` (lost on rebuild); a table per directory as the unit of work (a classical directory is often a performance, and a release spans several, [case study](../case-study-file-matching.md)); bulk signoff (for now).
