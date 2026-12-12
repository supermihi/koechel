---
title: Computing and storing candidates
tags: "#files"
status: open
summary: How candidates are grouped, computed from MB and stored, and what exactly each tier requires.
---

**Context:** D43 fixes the kinds of evidence and their order. The first step is tiers A to C, read-only: candidates are computed and shown, without review.

**Questions:**
- Schema and API of candidates (layer 2 of D38, recomputable).
- How files are grouped when IDs contradict each other, and how one release joins several groups.
- The exact rule of each tier, e.g. the tolerance for durations, and where candidates go that fit several editions equally (tier D).
- How merged and unknown MBIDs are treated.
- What matching reads from MB, and how its tests run without the mirror.
