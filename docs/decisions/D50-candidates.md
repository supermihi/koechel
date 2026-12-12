---
title: Computing and storing candidates
tags: "#files"
status: accepted
summary: The release is the unit of matching; every audio track needs a file; matching is a pure function of inventory and MB, replaced as a whole.
---

**Context:** D43 fixes the kinds of evidence and their order. This is how candidates come about, for tiers A to D. Measurements: [case study](../case-study-file-matching.md).

**Choice:** The release is the unit. IDs and directories nominate releases, and their files are mapped to its tracks. Every audio track needs a file of its own; data and video tracks don't count. Files can be in several candidates, and contradicting IDs are all followed.
- **A:** by track ID, otherwise by recording ID, among the files with the release's ID or one of its tracks'.
- **B:** every medium has a disc ID with its number of tracks; each track is confirmed by recording ID, or by position and duration (±3 s). A differing recording ID does not prevent this, but is shown as a conflict.
- **C:** recording IDs, joined across all directories. Releases with fewer than 5 tracks need a directory with nothing else. Dropped if its files are part of a larger candidate.
- **D:** releases that fit the same files are editions of one candidate, best evidence first; it is in tier D if several share the best.
- Merged MBIDs are resolved, unknown ones counted and ignored.
- Each match replaces all candidates, so reviews must not refer to their IDs. What is shown of MB is copied, so viewing needs no mirror. Candidates with files parked or gone are hidden (D51).
- The matcher is a pure function. Tests run it against a recorded extract of MB.

**Rejected:** matching by directory only (misses classical CDs that are filed by work); joining within a top-level directory (depends on the user's layout, and changes little); 80% of a disc as enough (hard to explain, belongs to E); a local copy of MB (a match takes half a minute).
