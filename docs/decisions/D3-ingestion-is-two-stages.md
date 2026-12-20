---
title: "Ingestion is two stages: fetch → snapshot, project → database"
tags: "#projection"
summary: Fetch MB broadly into a committed snapshot; project the snapshot to SQLite from scratch.
---

**Context:** The mirror replicates and the user edits MB, so the same release list is not reproducible over time.

**Choice:** *Fetch* writes a raw snapshot, refreshed only on purpose ([INGEST-REFRESH](../stories/INGEST-REFRESH.md)): adding a release fetches only what the snapshot lacks. It holds owned releases, their tracks, works with their ancestors via `parts` (the only work-work link that defines structure), and all referenced artists. *Project* builds SQLite from it from scratch and holds all model logic.

**Why:** Reproducible, offline, fast rebuilds; snapshot diffs show MB changes. A raw and broad snapshot lets projection evolve without re-fetching.
