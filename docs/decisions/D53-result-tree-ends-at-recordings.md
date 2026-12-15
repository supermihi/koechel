---
title: "The result tree ends at recordings; an album is its recordings; only track lists expand"
tags: "#ui #api"
status: accepted
summary: Recordings are the leaves of the result tree, an album is always a group of its recordings, only a recording's track list expands, all else is on its line; the response counts every kind of entity.
---

**Context:** Expanding the song *Maxwell's Silver Hammer* showed "with George Martin" and "Abbey Road (1-3)" as if they were its children. Ungrouped, *Abbey Road* was a leaf whose details were a plain tracklist, as subsumption left its recordings out; grouped by album, the same album opened to 17 heavy, expandable rows and "17 performances" in the title. The distinction between recording and track surfaced for pop (POP-ALB). Vocabulary: D52.

**Choice:**
- The tree is group keys › recordings. An album is its recordings: wherever an album is listed, grouped or not, it is a group of its matching recordings (subsumption moves them into the album instead of leaving them out). Further keys (album › composer for a box set) put groups in between.
- The only details are a recording's track list, titled relative to its work (D21), and only where it says more than the line: several tracks, or a single one that is a part of the work (*Songs Without Words, op. 53* owned as No. 5 alone). A song of one track has none. It is shown by an action that looks clearly different from opening a group; its mark is in the column of the groups' chevrons, but is no chevron.
- Everything else about a recording is on its line, in short and, on hover or selection, in full: the albums it is on that neither its headers nor "via album" name ("on Abbey Road", "also on 2 albums"), and its side performers ("+1", "with George Martin"). Track positions are shown nowhere.
- Within an album, a recording that matches only by that album's title is direct: *Abbey Road* is the only result of `abbey`, and its songs should not look weak.
- The response counts the distinct albums, recordings, works (root works), composers and performers (main performers) among all results, indirect ones included, and how many indirect results there are. Clients show all of these counts.
- API: result nodes are recordings, albums are groups. An album's endpoint returns its recordings in album order, as the same rows as in results; a recording's endpoint returns its tracks. How group contents are loaded: D54, as is how an album offers its recordings that do not match.
- Recordings of parts of a work (D37) may later contain recordings and open like a group; nothing here assumes leaves have no structure.

**Rejected:** an album as a leaf whose details are its tracklist (the same album was a tracklist ungrouped and recordings grouped; printed track titles differ from the recordings' titles); recordings as nodes above their tracks, single ones drawn as tracks (two kinds of leaves); details as children of an expandable row (reads as structure); details for every recording, with its albums, positions and side performers (a single song's said nothing the line did not: under `octopus abbey`, "Abbey Road (1-3)" below "via album Abbey Road"); track positions (an MB medium and track index says nothing about the music); a track list only for several tracks (among six *Songs Without Words*, the one owned as a single part looked empty); counting top-level groups and performances only (says "17 performances" for one album, nothing of works and artists); the track list's mark at the right end of the row (far from the chevrons, where eye and pointer are; looked like a button of its own, though a click anywhere on the row shows the tracks); a "+N" only on rows in some views (the tracklist hid side performers, the grouped rows showed them).

**Why:** The same album looks the same grouped or not, and a song is one line in every view.
