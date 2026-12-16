---
title: "Search as graph reachability: a fixed list of qualifying paths"
tags: "#search"
status: accepted
summary: A result has a qualifying path from every term, pill or free word; the paths are a fixed list per entity type.
---

**Context:** Artists, works, albums and recordings are related in many ways. Following only direct relations finds too little, following all of them connects nearly everything.

**Choice:** A recording or album is a result iff a qualifying path leads to it from every term. A term is a pill, or a free word, which acts as a pill for any entity whose name matches it. Paths: [search model](../reference/search.md#search-model). They are materialized in a bridge table, which answers results and suggestions alike.

**Rejected:**
- *A result matches a term only if all of it does, with only artists and works as terms:* excludes searching within an album (BOX-RESTRICT).
- *Arbitrary graph search:* unintuitive, and hard to implement.
- *Album credits match the album's recordings:* all 10 matches this adds in the test instance are wrong (Chailly for a concerto conducted by Kondrashin). A credit holds for some recording, membership for all.
- *Dropping borrowed matches if a neighbour on the album matches by itself:* adding a word could add results.
- *Album titles not matching recordings as free words:* `octopus abbey` would find nothing. The noise is ranked low instead (D41).

**Why:** Monotone by construction, one constraint model for pills and free text, and suggestions and grouping keys are the same paths read backwards. New stories add edges, not rules.
