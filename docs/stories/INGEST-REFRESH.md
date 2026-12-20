---
title: Take in what changed in MusicBrainz
tags: "#projection #ui"
status: partial
summary: When MusicBrainz has changed, sync on purpose, and review what it changes in my collection before it takes effect.
missing: the changes are counted by table, not shown as a diff (D44); the server checks for a replication only when asked
---

My music database does not change behind my back when MusicBrainz does. When the MusicBrainz mirror has replicated, Köchel says so, and adds nothing until I sync. If the sync changes nothing in my collection, it takes effect without asking; otherwise I see what it would change, as for adding ([INGEST-DIFF](INGEST-DIFF.md)), and only then does it take effect. After fixing something in MusicBrainz ([MB-FIX](MB-FIX.md)), I sync once the fix has reached the mirror.

## Acceptance criteria

- While the mirror is ahead of the music database, adding is refused, and the clients say why.
- Searching works on the old music database until a sync takes effect.

Decisions: [D3](../decisions/D3-musicbrainz-sources.md), [D44](../decisions/open/D44-what-if-diff.md)
