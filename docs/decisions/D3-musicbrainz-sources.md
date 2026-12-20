---
title: "Projection reads MusicBrainz through a source: the mirror, kept in sync, or an extract"
tags: "#projection #dev"
summary: Project builds SQLite from scratch, reading MB entities through a source; a home reads the mirror and adds only while in sync with it, tests read a committed extract.
---

**Context:** The mirror replicates and the user edits MB, so the MB data of the same releases changes over time. The music database should change only on purpose ([INGEST-REFRESH](../stories/INGEST-REFRESH.md)), and tests need fixed MB data without a mirror.

**Choice:**
- *Project* builds `kv.sqlite` from scratch (P4) and holds all model logic. It reads MB through a *source* of entities (a release with its MB tracks, an MB recording, a work with its `parts` parent, an artist), level by level, and decides itself what it reads. It reads one state of MB: from the mirror, in one transaction.
- A home's source is the mirror, which is part of the installation. The music database knows the replication sequence it was projected from. While the mirror is ahead, adding is refused until a *sync*: project into a temporary database and compare with `kv.sqlite` (D44); if the collection is unchanged, it is swapped in without asking, else after the user has seen the changes. Project alone, while behind, is a sync.
- Tests read an *extract*: the entities a projection read from the mirror, as JSON, one file per entity, committed per test instance and re-recorded only on purpose, so that its diff shows what changed in MB.
- The source is entity-level so that a third one fits: MB's web service behind a cache, for users without a mirror.

**Rejected:**
- *A snapshot in the home*, fetched once and extended by what new releases lack: it mixes states of MB (a merged artist becomes two). Its one benefit, telling MB's changes from a heuristic's, matters only in development, where the developer controls replication.
- *Incremental projection*, so that only new releases need MB data: adding one can merge recordings and change performers or tracklists elsewhere (D12, D32), a changed heuristic needs a full rebuild anyway, and the database would no longer be a projection (P4).
- *A cache in MB's schema:* projection would carry MB's normalization and its schema changes, and tests would need Postgres.
