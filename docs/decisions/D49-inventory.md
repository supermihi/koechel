---
title: "Inventory: a file is its path, tags are stored raw"
tags: "#files"
status: accepted
summary: A file is identified by its path for now; all its tags are stored raw, and identifications derived from them.
---

**Context:** What the inventory (D38) records, what makes a file the same file, and how it is scanned.

**Choice:**
- A file is identified by its path. A retagged file stays the same, a moved one becomes a missing and a new one.
- All textual tags are stored as they are in the file; which IDs they contain is derived when reading. Better rules need no rescan.
- A file is read again only if its size or modification time changed, or on request. Files that vanish are marked missing, never deleted. A root that is unavailable or suddenly empty fails instead.
- Tags are read by `lofty`, through its per-format tags. Formats it does not support are recorded as unreadable.
- Scans run in the background of the server and are polled.

**Rejected:**
- *A hash of the audio as identity:* deferred, not excluded. Reading everything once takes hours, and files are not being renamed. ffmpeg's hash of the encoded packets survived retagging in all seven formats tried. Adding it later is a migration; copies of the same audio then share a hash.
- *lofty's generic tag:* drops keys it does not know, among them most disc IDs.
- *ffprobe:* hides ID3 `UFID` frames, the home of the MB recording ID.

**Why:** The simplest inventory that matching (D43) can build on. MB recording IDs that tags lack can later be guessed by AcoustID fingerprints, which is independent of the identity of files.
