---
title: "Each level has its own order, with a named default"
tags: "#search #api #ui"
summary: Every level of the result tree, recordings included, is ordered by a field of its own; the default is one of them, and indirect results stay last.
---

**Context:** Lists should be ordered by the user's criteria (WP-ARTIST), per level of a grouping, and also when ungrouped.

**Choice:** The query orders each level separately: a group key's level or the recordings, by a field and a direction. A level without an order has a default that is one of its fields (artists and works by name, albums by artist, recordings in track order). In any order, indirect results stay after direct ones. In the web app, each grouping pill that is on carries its level's order, and a fixed last pill that of the recordings, so an ungrouped list needs no other control. Keys turned on keep a fixed order, a composer before their works. Rules: [search model](../reference/search.md#order), [UI concepts](../reference/ui.md).

**Rejected:**
- *"Relevance" as the default:* says nothing to the user, and it differed from every field only by putting direct results first.
- *Mixing indirect results into explicit orders:* the default and choosing its field would differ again. Whether indirect results need ranking at all is for the stories (WP-ALL-FREE, POP-ALB) to settle.
- *Forbidding redundant groupings (work › composer):* the shared header makes them harmless; only the order in which keys are turned on had to change.
- *Sorting by column headers:* covers only the recordings, not the groups.

**Why:** One rule for every level, and a default the user can name and reverse.
