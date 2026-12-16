---
title: What-if diff and flags
tags: "#files #ui"
summary: How to show what a release would change in the collection, and what flagging a part of it does.
---

**Context:** Before accepting a release, the user wants to see how the collection changes, and to flag what is wrong or missing.

**Candidate:** the diff of two projections (D3), of the collection and of the collection with the candidate.
- Entities and edges are *added, removed, changed* or *merged*: a new release can merge recordings, change main performers (D32), or replace an album's tracklist by that of an earlier edition.
- Recordings are matched by shared tracks. Their ID hashes their tracks (D12), so it changes when they grow.
- The same diff answers "what if I re-fetch?" and "what if I change a heuristic?".
- A flag points at a diff line and never overrides data. *Wrong match* sends the files back to the queue; *MB wrong or incomplete* is fixed in MB and re-fetched; *projection wrong* is input for decisions such as D35 and D37.

**Questions:** what identifies a flagged line across rebuilds; whether flags block accepting; whether projecting everything per candidate is fast enough; where the personal snapshot lives, and whether a candidate is fetched into it or into a temporary one; how much detail the diff shows by default; whether there are user rules for which entities and relationships of a collection are relevant (they would be user data that survives a rebuild, so they would belong to `collection.sqlite`, D38).
