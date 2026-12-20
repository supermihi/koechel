---
title: "Testing: one small test instance, assertions on stable properties"
tags: "#dev"
summary: Tests run against a fixed set of owned releases with targeted noise and assert only stable properties.
---

**Context:** Search results must be reviewable, while data, noise and heuristics change rapidly.

**Choice:** A test instance is a fixed list of owned releases: the stories' related data plus targeted noise, each noise entry stating which behaviour it guards. Acceptance tests check e.g. "Rachmaninov is among the suggestions", never exact lists or formatting. No golden files; no shell scripts unless trivial.

A test instance is a collection file (D38). Its audio files are virtual: listed in YAML with path, duration and raw tags, mostly generated from the tracklists of its MB extract (D3), so that every state of ingestion (each kind of evidence, identified, added, parked, unreadable) has an entry without sample audio. Real audio files only test reading tags.

**Why:** A small truth makes results reviewable, and noise proves that search filters. Tests should fail when a story breaks, not when data changes.

**Rejected:** *a tree of sample audio files* for ingestion: every state would need a rip of its own, and its MB data an extract.
