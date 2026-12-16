---
title: "Results are grouped by keys; indirect results rank low"
tags: "#search"
status: accepted
summary: Results are grouped by any list of keys; indirect results rank below direct ones; albums stand for their songs.
---

**Context:** The same matches should be listable as recordings, works, albums or composers, without weak matches or an album's individual songs drowning what the user looks for.

**Choice:** Grouping keys, ranking and subsumption are presentation on top of matching (D15). Rules: [search model](../reference/search.md#grouping). Ranking and subsumption are to be tuned on a larger collection.

**Rejected:**
- *A result type per query:* cannot list the albums containing an artist's recordings, nor their composers.
- *A coverage threshold for direct albums:* cannot tell a two-composer album (1 of 2) from a compilation.
- *Hiding indirect results:* sometimes they are the only ones (`octopus abbey`), and dropping an indirect album loses direct recordings on it.
- *Subsuming all recordings:* under Argerich her concertos vanish while box-set tracks remain. *Subsuming none:* `beatles` lists every song.

**Why:** One matching rule with independent presentation, which can change without changing what is found.
