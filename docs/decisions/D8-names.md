---
title: "Names: one display name, several searchable ones, matched by word prefix"
tags: "#search"
status: accepted
summary: One time-independent display name per entity; MB name, aliases and credited-as names are searchable by diacritic-insensitive word prefixes.
---

**Context:** MB has many names per entity, some valid only for a period.

**Choice:** One display name by a ranked language list. Searchable are the MB name, aliases in the configured languages and credited-as names (what is printed on the product). Text matches them by FTS5 word prefixes without diacritics. Rules: [search](../reference/search.md#names).

**Rejected:**
- *Names by recording date:* time-dependent matching is confusing ("I neither know nor care when that orchestra was renamed").
- *Locale-less aliases:* mostly noise.
- *Substring matching:* mid-word fragments (`maninov`) match.
