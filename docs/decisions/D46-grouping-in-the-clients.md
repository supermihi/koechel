---
title: "Grouping in the clients: chosen by hand, off by default"
tags: "#ui #tui"
status: accepted
summary: The user chooses the grouping, initially none; an album header opens like any group, to its matches.
---

**Context:** How clients present the result tree (D42). What they show: [UI concepts](../reference/ui.md).

**Choice:**
- No grouping by default; it lasts for the session.
- Groups start closed: grouped by album, the test instance has 11 groups with 166 rows.
- An album header opens like any group, to its matches; it has no details (D53).
- A line leaves out the artists that the pills and its enclosing headers name. An artist pill or key names that artist. An album's credit or a work's composers name a list of a row (its composers, its main performers) only if they cover the list and are all in the row, so that a duo album does not hide one of the two on a solo track. Also left out: album years an enclosing album has, the enclosing album on a row, and a single track named like its work.
- A work header reads like the first line of its rows, *Composer: title*, so that grouping by work lifts that line into the header instead of rewriting it. An album header keeps *title — credit*, as rows never name their album's title; a work suggestion keeps the composer after the title it completes.
- A group whose single member is a group shares its header, on every level: *Abbey Road › Maxwell's Silver Hammer*. A group with a single result looks like any other, unless the result would say nothing but its length: then the result shares the header.
- TUI: a Ctrl key for grouping, since letters typed in the results go to the search field.

**Rejected:** the whole tracklist as an album's details (D53); grouping by album by default (a shorter start screen, but every recording one level down, against WP-ALL and WP-ONE); automatic grouping (the layout would jump while typing; it would not make switching the grouping look less different, only make it happen unasked); *title — composer* in work headers, like album headers (switching to work grouping rewrote every row's first line); one key for matches and all recordings, with the others as a last child (an extra line in every album); merging a single result into its header whenever it is alone (a list of works would mix two kinds of lines, against WORKS-COMPOSER; doing it only below the top level would be confusing); naming the known performers anyway when a row would be empty (it repeats what the header says); hiding an album credit's artists wherever they appear (the row of one composer on a two-composer album would no longer say which one); composer order within albums (*Abbey Road* would start with *Reprise*).

**Why:** Finding one recording stays flat and quick; exploring is one key away.
