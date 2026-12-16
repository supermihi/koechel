---
title: What if I added this release?
tags: "#files #ui"
status: planned
summary: Before accepting a release, see how the collection would change, and flag what is wrong.
missing:
---

Before I accept a release, I see how my collection would change: new entities, new edges, and what else becomes different. I can flag lines that are wrong, or that something is missing.

**Open**: [D44](../decisions/open/D44-what-if-diff.md)

## Acceptance criteria

- Viewing the diff changes nothing.
- A release that adds a second copy of an owned recording shows the recording as existing, not as new.
