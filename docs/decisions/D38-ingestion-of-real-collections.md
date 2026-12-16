---
title: Ingestion of real collections
tags: "#files #projection"
status: accepted
summary: The user truth is whole owned releases, accepted by hand into a durable collection database; kv.sqlite stays a projection.
---

**Context:** A large collection of audio files has to be mapped to MB releases, step by step, over a long time. The result is user data, whereas `kv.sqlite` is rebuilt from scratch (D3).

**Choice:** A separate database `collection.sqlite` with three layers: the *inventory* of files (D49), *candidates* for what they could be (D43, recomputable), and the *review*, what the user decided (irreplaceable, so migrated, never rebuilt).

- The user reviews every candidate by hand. The accepted releases are the user truth.
- A release is owned as a whole; search and derivation never look below it. Missing files are flagged in review; partial ownership could at most become per-track playability.
- An accepted file links to an MB track by its MBID, with release, disc, position and MB recording as fallback when MB changes.

**Rejected:** tables in `kv.sqlite` (lost on rebuild); the directory as the unit of work (a classical directory is often a recording, and a release spans several, [case study](../case-study-file-matching.md)).
