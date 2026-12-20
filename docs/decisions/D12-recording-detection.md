---
title: Recording detection
tags: "#model"
summary: Adjacent tracks with the same root work and key performers form a recording; every track is in exactly one.
---

**Context:** MB has no entity for a recording; its recordings are tracks.

**Choice:** Detect runs of tracks with the same root work and key performers, and merge runs that share tracks. The root work is reached by climbing `parts`, except collection membership, preferring a `movement` link where a work has several parents. Tracks without a work, or with several, are recordings of their own without a work. A recording lists each track once, titled relative to its work. Exact rules: [data model](../reference/data-model.md#recordings).

**Rejected:**
- *Climbing all `parts` links:* a song would become a recording of its whole collection.
- *The smallest MBID among several parents:* arbitrary; a soundtrack listing a concerto movement as a plain part took the movement away from its concerto.
- *MB track titles for a recording's tracks:* they differ per album, while a recording is the same music everywhere.

**Why:** The simplest rule that gets the test instance right: Argerich on 2 albums is 1 recording, split movements stay whole, Rubinstein's interleaved études stay separate excerpts. It relies on MB's work data being complete.
