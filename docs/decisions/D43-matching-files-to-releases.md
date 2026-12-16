---
title: Matching files to releases
tags: "#files"
status: accepted
summary: The release is the unit of matching; candidates are ordered by explainable tiers of evidence instead of scores.
---

**Context:** Most files of the first collection carry an MB recording MBID and few a release or MB track MBID, so releases have to be recovered from sets of MB recordings. Measurements: [case study](../case-study-file-matching.md).

**Choice:** IDs and directories nominate releases, and files are mapped to their MB tracks. Candidates are ordered by the kind of evidence, which is shown to the user. Rules: [files](../reference/files.md#candidates).

**Rejected:**
- *A numeric confidence:* not explainable, needs calibration.
- *Matching by directory only:* misses classical CDs that are filed by work.
- *80% of a disc as enough:* hard to explain; incomplete coverage belongs to tier E.
- *`.album` files* (dumps of a predecessor of Köchel) *as evidence for a release:* outdated; at most evidence for grouping files.
- *A local copy of MB:* a match against the mirror takes half a minute.
