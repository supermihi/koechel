---
title: "What clients show: grouping chosen by hand, nothing said twice"
tags: "#ui"
summary: The user chooses the grouping, initially none, and a line leaves out what the pills and its headers already say.
---

**Context:** How clients present the result tree (D53).

**Choice:** No grouping by default, and groups start closed. A line leaves out what its context says, and a group whose only member is a group shares its header. Side performers take only space that a row has anyway. A work reads *Composer: title* if MusicBrainz credits tracks of it to the composer, as its style guide does for classical music, and *title – composer* otherwise; rows and headers alike. The web app has one switch, *Zen*, for a view of only the core data: there a composer stays where it leads the title, as it identifies a classical work, and goes where it follows one. Rules: [UI concepts](../reference/ui.md). Clients may differ, as the web and the TUI serve different uses.

**Rejected:**
- *Grouping by album by default:* a shorter start screen, but every recording one level down (against WP-ALL and WP-ONE).
- *Automatic grouping:* the layout would jump while typing.
- *Merging any single result into its header:* a list of works would mix two kinds of lines (against WORKS-COMPOSER).
- *Hiding an album credit's artists wherever they appear:* on a two-composer album, a row would no longer say which composer is its own.

- *Composer: title for every work:* right for a concerto, but on a pop album the same songwriters lead every line and the titles get lost.
- *Title – composer for every work:* gives up what a classical listener expects, although the data tells the two apart.
- *Side performers as a count, named in full on selection:* wastes a line on "+5" and makes the layout jump, and the first row, selected by default, looks unlike the others. The TUI still expands on selection, as it has no hover.

- *A setting per detail:* what is wanted is one composed look, to flip as a whole.

**Why:** Finding one recording stays flat and quick; exploring is one key away.
