---
title: "The HTTP API: stateless, specified by a generated spec"
tags: "#api #ui"
summary: Clients reach the engine only through a stateless HTTP API (P1), specified by a generated OpenAPI spec.
---

**Context:** P1 needs a boundary that clients cannot bypass, and an API that serves clients of different sizes.

**Choice:**
- Only the server calls `Engine`. Without `--server`, clients serve the database in-process, still over real HTTP. The terminal clients live in a crate that depends on the API alone, so the compiler enforces the boundary.
- Stateless: a query is `POST`ed with the whole selection state, the search field's text included (the server splits it into words); entities are `GET` by kind and id, and a row equals its entity's summary.
- Rows carry structured credits. Whom to show, and how many, is up to the client.
- The OpenAPI spec is generated from the handlers and wire types, committed, and the only API reference.

**Rejected:**
- *An endpoint that expands a row by id:* puts a UI concept into the API, and forces different entities' contents into one type.
- *Display choices in the server* (key performers, preformatted text): they depend on the client's space and on what is already on screen.
