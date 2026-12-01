---
title: Take stock of my audio files
tags: "#files"
status: planned
summary: Scan directories into an inventory and report how much of it is identified.
missing:
---

I point Köchel at my music directory. It records what is there and shows me, per directory, how many files carry which identification (release, track, recording, disc ID) and how many are resolved.

Decisions: [D38](../decisions/D38-ingestion-of-real-collections.md)

## Acceptance criteria

- Scanning again finds added, changed and removed files. A file that was moved or retagged is still the same file and keeps its review decisions.
- Audio files and their tags are never written to.
- Directories can be excluded.
- A file that cannot be read is reported and does not stop the scan.
