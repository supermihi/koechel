---
title: "Running from source: cargo aliases + `KOECHEL_DB`; harness is test-data tooling"
area: process
status: accepted
summary: Run from source via cargo aliases and KOECHEL_DB; harness is test-data tooling only.
---

**Context:** How to run from source, against which database.

**Choice:** Cargo aliases, with the database from `KOECHEL_DB` or `--db`. The harness only fetches and rebuilds test data.

**Rejected:** `cargo harness koechel|tui` wrappers: a third entry point that only injected a `--db` path.

**Why:** The default database lives in the environment: the dev checkout defaults to the test instance, installed binaries will default to the personal collection, never the test data.
