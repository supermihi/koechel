---
title: "Parking: files are left alone until unparked"
tags: "#files"
status: accepted
summary: Files and directories can be parked at any time and are left alone until unparked; scan exclusions do not exist.
---

**Context:** Parts of a collection are not to be worked on, or not now. Where the music is and what to work on are different questions.

**Choice:** Parking means "propose nothing for this until I say so". It is a reversible review decision (D38), other than rejecting a candidate.
- Marks are stored per path, for files and directories, at any time, with an optional note. The mark on the nearest ancestor counts, so an album can be unparked inside a parked directory. Marks below stay when a directory is parked or unparked, unless asked to clear them.
- Scans ignore marks, so unparking takes effect at once. Coverage counts parked files separately.
- Matching uses parked files neither as evidence nor for completeness. Candidates with files parked later are hidden until they are unparked.
- Parking a directory does not affect accepted files in it.
- Exclusions were migrated to marks. A mark on a file does not follow it when moved, like all else (D49).

**Rejected:** exclusions, as scan settings (directories only, a rescan to undo, invisible in reports), also next to parking; a flag per file (new files in a parked directory would show up); parking until a date (no need yet); marker files or moving files (files are never touched).
