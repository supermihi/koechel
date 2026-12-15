---
title: Loading the contents of groups
tags: "#api #ui"
status: open
summary: Should results carry only the members of open groups, and how do clients ask for them?
---

**Context:** With albums as groups of their recordings (D53), a broad query returns every matching recording. A recording row is about 450 bytes of JSON; a collection of 8–10,000 recordings would send 4–5 MB on every keystroke, as results update while typing. Today an ungrouped broad query sends only album rows.

**Options:**
- *Open paths in the query:* the query names the open groups by their keys; one response holds the top level and the members of those groups. Stateless (D23); one request per keystroke, consistent with the query.
- *A request per group:* results hold the top level, a group's members are fetched when it opens. A changed query needs one request per open group, and answers from different queries must be reconciled.
- *Everything at once,* as now: simplest, until it is measured to be too slow.

Pagination of the top level (a few thousand headers at most) and virtual scrolling are separate questions. To be measured on a real collection or a large test instance.
