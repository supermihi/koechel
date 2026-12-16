---
title: Matching files to releases
tags: "#files"
status: accepted
summary: Candidates come from disc IDs first, then directories; explainable tiers instead of scores order the queue.
---

**Context:** Most files of the first collection carry an MB recording MBID and few a release or MB track MBID, so releases have to be recovered from sets of MB recordings. Measurements: [case study](../case-study-file-matching.md).

**Choice:** Files are grouped by release ID or disc ID first, and by directory otherwise; one release may join several groups. Candidates are ranked by the kind of evidence, which is shown to the user:

| Tier | Evidence |
|---|---|
| A | release or MB track IDs, all MB tracks covered |
| B | disc ID, confirmed by MB recording IDs or durations |
| C | MB recording IDs cover exactly one release completely |
| D | several editions fit equally well |
| E | incomplete coverage, or text / AcoustID only |

Tiers only order the queue, they decide nothing (D38). Missing MB tracks raise a flag (D38). `.album` files, dumps of an outdated predecessor of Köchel, are at best evidence for grouping files, never for choosing a release.

**Rejected:** a numeric confidence (not explainable, needs calibration); the directory as the unit (see D38); relying on `musicbrainz_trackid` as an MB track ID (it is an MB recording ID, [reference](../reference/musicbrainz.md)).
