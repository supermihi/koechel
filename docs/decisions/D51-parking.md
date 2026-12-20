---
title: "Parking: files are left alone until unparked"
tags: "#files"
summary: Files and directories can be parked at any time and are left alone until unparked; scan exclusions do not exist.
---

**Context:** Parts of a collection are not to be worked on, or not now. Where the music is and what to work on are different questions.

**Choice:** A reversible decision on a path, recorded in the collection file (D38) and inherited by everything below it. Rules: [files](../reference/files.md#parking).

**Rejected:**
- *Unparking part of a parked directory:* no use case yet; unparking the directory and parking its other parts does the same.
- *Scan exclusions:* directories only, a rescan to undo, invisible in reports.
- *A flag per file:* new files in a parked directory would show up.
- *Marker files or moving files:* files are never touched.
