---
title: Matching files to releases
tags: "#files"
summary: The release is the unit of matching; candidates are ordered by explainable evidence instead of scores, and shown by its strength, not its kind.
---

**Context:** Most files of the first collection carry an MB recording MBID and few a release or MB track MBID, so releases have to be recovered from sets of MB recordings. Measurements: [case study](../case-study-file-matching.md).

**Choice:** IDs and directories nominate releases, and files are mapped to their MB tracks. Candidates are ordered by the kind of evidence. The user sees its strength, whether one release fits or several, all the ways the files point to each edition, and for each file why it is taken. Rules: [files](../reference/files.md#candidates).

**Rejected:**
- *A numeric confidence:* not explainable, needs calibration.
- *Matching by directory only:* misses classical CDs that are filed by work.
- *80% of a disc as enough:* hard to explain; incomplete coverage is a weaker strength of its own.
- *Showing one kind of evidence per candidate (tiers A–D):* the letters mean nothing to the user, a release is often found in several ways at once, and every new kind of evidence (AcoustID, text tags) would add a tier to the UI. What the user decides on is how many releases fit.
- *`.album` files* (dumps of a predecessor of Köchel) *as evidence for a release:* outdated; at most evidence for grouping files.
- *A local copy of MB:* a match against the mirror takes half a minute.
