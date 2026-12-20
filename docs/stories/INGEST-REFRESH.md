---
title: Take in what changed in MusicBrainz
tags: "#projection #ui"
status: planned
summary: Re-fetch the releases of my collection on purpose, and review what it changes before it takes effect.
missing:
---

Adding a release fetches only what Köchel does not have yet, so my music database does not change behind my back when MusicBrainz does. When I want, e.g. after fixing something in MusicBrainz ([MB-FIX](MB-FIX.md)), I re-fetch: all releases, or some. I see what it would change in the collection, as for adding ([INGEST-DIFF](INGEST-DIFF.md)), and only then does it take effect.

Decisions: [D3](../decisions/D3-ingestion-is-two-stages.md), [D44](../decisions/open/D44-what-if-diff.md)
