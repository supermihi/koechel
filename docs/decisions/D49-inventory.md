---
title: "Inventory: a file is its path, tags are stored raw"
tags: "#files"
status: accepted
summary: A file is identified by its path for now; all its tags are stored raw, and identifications derived from them.
---

**Context:** What makes a file the same file, and what the inventory records of it.

**Choice:** A file is identified by its path. All textual tags are stored raw and IDs derived when reading, so that better rules need no rescan. Tags are read by `lofty`, through its per-format tags.

**Rejected:**
- *A hash of the audio as identity:* deferred, not excluded. Reading everything once takes hours, and files are not being renamed. ffmpeg's hash of the encoded packets survived retagging in all seven formats tried.
- *lofty's generic tag:* drops keys it does not know, among them most disc IDs.
- *ffprobe:* hides ID3 `UFID` frames, the home of the MB recording ID.
