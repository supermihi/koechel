---
title: "What clients show: grouping chosen by hand, nothing said twice"
tags: "#ui"
summary: The user chooses the grouping, initially none, and a line leaves out what the pills and its headers already say.
---

**Context:** How clients present the result tree (D53).

**Choice:** No grouping by default, and groups start closed. A line leaves out what its context says, and a group whose only member is a group shares its header. Side performers take only space that a row has anyway. Rules: [UI concepts](../reference/ui.md). Clients may differ, as the web and the TUI serve different uses.

**Rejected:**
- *Grouping by album by default:* a shorter start screen, but every recording one level down (against WP-ALL and WP-ONE).
- *Automatic grouping:* the layout would jump while typing.
- *Merging any single result into its header:* a list of works would mix two kinds of lines (against WORKS-COMPOSER).
- *Hiding an album credit's artists wherever they appear:* on a two-composer album, a row would no longer say which composer is its own.

- *Side performers as a count, named in full on selection:* wastes a line on "+5" and makes the layout jump, and the first row, selected by default, looks unlike the others. The TUI still expands on selection, as it has no hover.

**Why:** Finding one recording stays flat and quick; exploring is one key away.
