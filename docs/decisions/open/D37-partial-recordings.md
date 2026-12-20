---
title: Coverage of partial recordings
tags: "#model"
summary: How to model and show excerpts, which now look like recordings of the whole work, and recordings of a work's parts.
---

**Context:** An excerpt is a recording of the root work (D12), so a single Chopin étude reads "Études, Op. 10". Needed by WP-PARTIAL.

**Candidate:** *coverage*, the fraction of the work's leaf parts touched, so that a single aria does not pose as a recording of the opera. Full coverage does not prove completeness: MB's `partial` tells which parts are touched, never whether they tile. Projection reads only ancestors of linked works (D3), so it would have to read the untouched parts too.

**Nesting:** A recording of a deep work (an opera's acts) could contain recordings of its parts, opening like a group (D53), so that Act II of *Tannhäuser* can be found by its name. Excerpts and nested parts are one question: is a recording of its root work (D12, D12) or of the work it covers? If nested, the depth comes from the work tree, not from the number of tracks, so that all recordings of a work nest alike; MB's work trees are uneven in depth. Playing one act needs no nesting: the detail can head its tracks by part.

**Movements:** should recordings of movements be nodes of their own, so that `finale` finds the movement?
