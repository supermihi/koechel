---
title: "Grouping in the clients: chosen by hand, off by default"
tags: "#ui #tui"
status: accepted
summary: The user chooses the grouping, initially none; opening an album shows its matches, a separate action all its recordings.
---

**Context:** How clients present the result tree (D42). What they show: [UI concepts](../reference/ui.md).

**Choice:**
- No grouping by default; it lasts for the session.
- Groups start closed: grouped by album, the test instance has 11 groups with 166 rows.
- Two actions on an album header: open the group (its matches) and show all its recordings (D53).
- A line leaves out the artists that the pills and its enclosing headers name. An artist pill or key names that artist. An album's credit or a work's composers name a list of a row (its composers, its main performers) only if they cover the list and are all in the row, so that a duo album does not hide one of the two on a solo track. Also left out: album years an enclosing album has, the enclosing album in details, and a single track named like its work.
- A group whose single member is a group shares its header, on every level: *Abbey Road › Maxwell's Silver Hammer*. A group with a single result looks like any other, unless the result would say nothing but its length: then the result shares the header.
- TUI: Ctrl keys for grouping and hiding, since letters typed in the results go to the search field.

**Rejected:** the whole tracklist as an album's details (D53); grouping by album by default (a shorter start screen, but every recording one level down, against WP-ALL and WP-ONE); automatic grouping (the layout would jump while typing); one key for matches and all recordings, with the others as a last child (an extra line in every album); merging a single result into its header whenever it is alone (a list of works would mix two kinds of lines, against WORKS-COMPOSER; doing it only below the top level would be confusing); naming the known performers anyway when a row would be empty (it repeats what the header says); hiding an album credit's artists wherever they appear (the row of one composer on a two-composer album would no longer say which one); composer order within albums (*Abbey Road* would start with *Reprise*).

**Why:** Finding one recording stays flat and quick; exploring is one key away.
