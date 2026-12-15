---
title: "Results are a tree built by the server"
tags: "#api #search"
status: accepted
summary: Results are a tree of groups and rows, with everything query-dependent on the nodes; pills are artists, works and albums.
---

**Context:** The API shape for grouped, direct and indirect results (D41).

**Choice:** A query carries a list of group keys. The response is a tree: group nodes with an entity as key, result nodes with a row. Whatever depends on the query (match counts, indirect, the albums borrowed from) is on the nodes, so rows stay equal to their entity's summary (D23, D30).
- An album that is a result is always a group of its matching recordings, ungrouped too (D53); result nodes are recordings. Its other recordings come from the album, independent of the query.
- Whether an album is indirect depends on the query only, not on the enclosing groups. Whether a recording is depends on where it is: within an album that it borrows from, the album says why it matches, so it is direct there.
- A group says which key it is by: composers and performers are both artists, so nested groups would not show where the results without a key begin.
- A group by artist may have several keys, artists with the same results (D48).
- The response counts what it holds (D53).
- Suggestions and group keys share one type, an entity summary.
- Recordings are no pills and not suggested.

**Rejected:**
- *A flat list with keys, grouped by the client:* every client would reimplement overlap, ranking and subsumption.
- *Rows in a map, the tree holding ids:* few rows are repeated (1.4 main performers on average).
- *Hiding indirect results*, as part of the query so that a hidden album was no key and the direct recordings on it stayed listed (Argerich's Scherzo, owned only on *Klavier Kaiser*): ungrouped it changed nothing visible, and with albums as groups (D53) it would have emptied an album whose songs match only by its title (`abbey`). Ranking them last, after a divider, is enough. Filtering in the client was worse still: dropping an indirect album would lose direct recordings.
- *Recording pills:* a recording is named like its work, so the work's suggestion is enough. The exception, recordings without a work, are found by free text.
