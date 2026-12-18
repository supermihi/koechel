---
title: What if I added this release?
tags: "#files #ui"
status: planned
summary: Before approving a release, see how the collection would change, and flag what is wrong.
missing:
---

Before I approve a release, matched or without files, I see how my collection would change: new entities, new edges, and what else becomes different, shown like search results with the changes marked. I can flag lines that are wrong, or that something is missing. Approving makes the release part of the collection at once.

**Open**: [D44](../decisions/open/D44-what-if-diff.md)

## Acceptance criteria

- Viewing the diff changes nothing.
- Only approved releases are in the collection.
- A release that adds a second copy of an owned recording shows the recording as existing, not as new.
