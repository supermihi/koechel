---
title: "What clients show: grouping chosen by hand, nothing said twice"
tags: "#ui"
status: accepted
summary: The user chooses the grouping, initially none, and a line leaves out what the pills and its headers already say.
---

**Context:** How clients present the result tree (D53).

**Choice:** No grouping by default, and groups start closed. A line leaves out what its context says, and a group whose only member is a group shares its header. Rules: [UI concepts](../reference/ui.md). Clients may differ, as the web and the TUI serve different uses.

**Rejected:**
- *Grouping by album by default:* a shorter start screen, but every recording one level down (against WP-ALL and WP-ONE).
- *Automatic grouping:* the layout would jump while typing.
- *Merging any single result into its header:* a list of works would mix two kinds of lines (against WORKS-COMPOSER).
- *Hiding an album credit's artists wherever they appear:* on a two-composer album, a row would no longer say which composer is its own.

**Why:** Finding one recording stays flat and quick; exploring is one key away.
