---
title: "The result tree ends at recordings; tracks are a detail"
tags: "#ui #api"
status: accepted
summary: Recordings are the leaves of the result tree, an album's content is always its recordings, tracks are a separate detail; the response counts every kind of entity.
---

**Context:** Expanding the song *Maxwell's Silver Hammer* showed "with George Martin" and "Abbey Road (1-3)" as if they were its children. Ungrouped, *Abbey Road* expanded to a plain tracklist; grouped by album, the same album opened to 17 heavy, expandable rows and "17 performances" in the title. The distinction between recording and track surfaced for pop (POP-ALB). Vocabulary: D52.

**Choice:**
- The tree is group keys › recordings. An album's content in the tree is always its recordings, never a flat tracklist; further keys (album › composer for a box set) put groups in between.
- Tracks are a detail: a recording's tracks titled relative to its work (D21), the albums it is on with positions, an album's tracklist. It is shown by an action of its own, which looks clearly different from opening a group, and only where it says more than the line.
- A line with side performers always says so, with their names on hover or focus.
- The response counts the distinct albums, recordings, works (root works), composers and performers (main performers) among all results, indirect ones included unless hidden, and how many indirect results there are. Clients show all of these counts.
- Recordings of parts of a work (D37) may later contain recordings and open like a group; nothing here assumes leaves have no structure.

**Rejected:** performances as nodes above their recordings, single ones drawn as tracks (two kinds of leaves); details as children of an expandable row (reads as structure); counting top-level groups and performances only (says "17 performances" for one album, nothing of works and artists); a "+N" only on rows in some views (the tracklist hid side performers, the grouped rows showed them).

**Why:** The same album looks the same grouped or not, and a song is one line in every view.
