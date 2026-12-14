---
title: Documentation structure
tags: "#dev"
status: accepted
summary: One home per kind of fact (story, reference, decision, git log); headers make them skimmable.
---

**Context:** A status file, an MVP document and a flat decision log duplicated each other, and had to be read completely to know the current behaviour.

**Choice:** One file per story and per decision, with a header of one-line fields that tags it by aspect from a closed vocabulary; a reference that describes only what is true now; no status file, milestone or committed list of entries. Open questions are decisions with status `open`. Rules: AGENTS.md, and the `index.md` of stories and decisions.

**Rejected:** an MVP milestone (the project iterates continuously); a generated index, also per tag (`rg` on the headers is one, and cannot be stale); a single `area` per decision, or folders by area (aspects are orthogonal, e.g. files and UI).

**Why:** a session reads the headers and only the files that concern its increment.
