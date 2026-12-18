---
title: Ingestion of real collections
tags: "#files #projection"
summary: Files are matched to releases, releases approved into the collection, both by hand; all user decisions live in one YAML file, everything else is rebuildable.
---

**Context:** A large collection of audio files has to be mapped to MB releases, step by step, over a long time. The result is user data, whereas `kv.sqlite` is rebuilt from scratch (D3).

**Choice:** Two signoffs, recorded in a collection file `collection.yaml`:
- *Matched:* the user confirms which release, edition included, a set of files is, and which file is which MB track. *Candidates* (D43) propose matches.
- *Approved:* the user approves a release after seeing what it changes (D44). Only approved releases are fetched and projected.
- The collection file holds all user decisions: releases with their state and their track → file mapping, and parks (D51). Files are optional, e.g. for a record shelf. Paths are relative to named roots. A test instance is a collection file (D6).
- `collection.sqlite` holds the *inventory* (D49) and the candidates, and can be rebuilt by a scan and a match. The snapshot (D3) lives next to the collection file; whether it is tracked in git is up to the user.
- A release is owned as a whole; search and derivation never look below it. Missing files are flagged when matching.
- A matched file links to an MB track by its MBID, with release, disc, position and MB recording as fallback when MB changes.

**Rejected:**
- *User decisions in `collection.sqlite`:* neither readable nor diffable, and needs migrations. Tables in `kv.sqlite` would be lost on rebuild.
- *Writing release and track IDs into the files' tags:* the music directory stays read-only, a reproducible working set.
- *Rejecting a candidate:* matching the files elsewhere removes it; if no candidate is right, the files are parked with a note.
- *One signoff:* a match can be confirmed in batches, an approval needs the diff; a release without files needs no match.
- *The directory as the unit of work:* a classical directory is often a recording, and a release spans several ([case study](../case-study-file-matching.md)).
