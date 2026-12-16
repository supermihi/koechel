---
title: "Results are a tree built by the server, ending at recordings"
tags: "#api #search #ui"
status: accepted
summary: The server returns a tree of groups with recordings as leaves; an album is always a group of its recordings.
---

**Context:** The API shape for grouped, direct and indirect results (D41).

**Choice:** A query carries a list of group keys, and the response is a tree: group nodes keyed by entities, result nodes that are recordings, and counts of what it holds. Whatever depends on the query is on the nodes, so rows stay equal to their entity's summary (D27).
- An album is a group of its matching recordings wherever it is listed, grouped or not.
- Sibling groups by composer or performer with the same recordings are merged into one group with several keys (*Lennon, McCartney*).
- The only details are a recording's track list, and only where it says more than the recording's line.
- How the tree becomes lines is up to each client (D46).
- Recordings are no pills: one is named like its work.

**Rejected:**
- *A flat list with keys, grouped by the client:* every client would reimplement overlap, ranking and subsumption.
- *Merging groups in the clients:* merging changes what the tree is, and two implementations drifted apart.
- *The server returns lines, or says where a credit is already named:* both depend on the client's view.
- *An album as a leaf whose details are its tracklist:* the same album would look different grouped and ungrouped, and printed track titles differ from the recordings' titles.
- *Details for every recording* (albums, positions, side performers): for a song they say nothing its line does not.

**Why:** The same album looks the same grouped or not, and a song is one line in every view.
