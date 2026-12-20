---
title: Ingestion of real collections
tags: "#files #projection"
summary: Files are matched to releases, releases approved into the collection, both by hand; all user decisions live in one collection file.
---

**Context:** A large collection of audio files has to be mapped to MB releases, step by step, over a long time. The result is user data (P4).

**Choice:** Two signoffs, recorded in a collection file `collection.yaml`:
- *Matched:* the user confirms which release, edition included, a set of files is, and which file is which MB track. *Candidates* (D43) propose matches.
- *Approved:* the user approves a release after seeing what it changes (D44). Only approved releases are fetched and projected.
- The collection file holds all user decisions: releases with their state and their track → file mapping, parks (D51), and the settings of the music database, such as the languages of names. Files are optional, e.g. for a record shelf. A test instance is a collection file (D6).
- *Fetch* and *project* (D3) are separate steps of the API: fetch is a background job that needs the mirror, project a request that replaces the music database. Each can be repeated, and its outcome inspected, on its own.
- Undoing a match or an approval is a hand edit of the collection file.
- *Roots:* a root is a fixed name and a directory; every path in the collection file is relative to a root. Changing a root's directory relocates it: all decisions follow. Removing a root that holds decisions (matches or parks) is refused unless forced, which drops them.
- The collection file lives in the home, next to `collection.sqlite`, which holds the *inventory* (D49) and the candidates, the projections of the collection file, a scan and a match (P4). The snapshot (D3) lives next to the collection file; whether it is tracked in git is up to the user.
- A release is owned as a whole; search and derivation never look below it. Missing files are flagged when matching.
- A matched file links to an MB track by its MBID, with release, disc, position and MB recording as fallback when MB changes.

**Rejected:**
- *User decisions in a database* (`collection.sqlite`, `kv.sqlite`): P4.
- *Writing release and track IDs into the files' tags:* P2.
- *Rejecting a candidate:* matching the files elsewhere removes it; if no candidate is right, the files are parked with a note.
- *Fetch and project as one step:* harder to debug, and projecting is to become interactive.
- *One signoff:* a match can be confirmed in batches, an approval needs the diff; a release without files needs no match.
- *Roots as bare absolute paths:* a moved collection (mount point, NAS, another machine) would orphan all decisions and need a full rescan.
- *Checking that a relocated root holds the known files:* the user knows where the music is; a wrong directory shows as missing files and is undone by setting it back.
- *Keeping the decisions of a removed root as orphans:* state that nobody sees.
- *The directory as the unit of work:* a classical directory is often a recording, and a release spans several ([case study](../case-study-file-matching.md)).
