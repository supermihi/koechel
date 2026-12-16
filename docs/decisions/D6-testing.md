---
title: "Testing: one small test instance, assertions on stable properties"
tags: "#dev"
status: accepted
summary: Tests run against a fixed set of owned releases with targeted noise and assert only stable properties.
---

**Context:** Search results must be reviewable, while data, noise and heuristics change rapidly.

**Choice:** A test instance is a fixed list of owned releases: the stories' related data plus targeted noise, each noise entry stating which behaviour it guards. Acceptance tests check e.g. "Rachmaninov is among the suggestions", never exact lists or formatting. No golden files; no shell scripts unless trivial.

**Why:** A small truth makes results reviewable, and noise proves that search filters. Tests should fail when a story breaks, not when data changes.
