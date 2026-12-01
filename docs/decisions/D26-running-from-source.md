---
title: "Running from source: cargo aliases + `KOECHEL_DB`; `cargo testdata` is test-data tooling"
tags: "#dev #projection"
status: accepted
summary: Run from source via cargo aliases and KOECHEL_DB; cargo testdata only fetches and rebuilds test instances.
---

**Context:** How to run from source, against which database.

**Choice:** Cargo aliases, with the database from `KOECHEL_DB` or `--db`. `cargo testdata` only fetches and rebuilds test instances. Fetch and project are core (D3); `testdata` only supplies a test instance's owned releases and settings. `kv` commands for them wait for a real source of owned releases (D38).

**Rejected:**
- `cargo harness koechel|tui` wrappers: a third entry point that only injected a `--db` path.
- One `harness` crate for test instances and acceptance tests: the name said neither.

**Why:** The default database lives in the environment: the dev checkout defaults to the test instance, an installed `kv` will default to the personal collection (location: D38), never the test data.
