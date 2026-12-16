---
title: "API first: every client uses only the HTTP API"
tags: "#api #ui"
status: accepted
summary: All clients and acceptance tests use only a stateless HTTP API, specified by a generated OpenAPI spec.
---

**Context:** Clients could call the engine directly.

**Choice:**
- Only the server calls `Engine`. Without `--server`, clients serve the database in-process, still over real HTTP. The terminal clients live in a crate that depends on the API alone, so the compiler enforces the boundary.
- Stateless: a query is `POST`ed with the whole selection state, the search field's text included (the server splits it into words); entities are `GET` by kind and id, and a row equals its entity's summary.
- Rows carry structured credits. Whom to show, and how many, is up to the client.
- The OpenAPI spec is generated from the handlers and wire types, committed, and the only API reference.

**Rejected:**
- *Acceptance tests against `Engine`:* would not prove that the API fulfils the stories.
- *An endpoint that expands a row by id:* puts a UI concept into the API, and forces different entities' contents into one type.
- *Display choices in the server* (key performers, preformatted text): they depend on the client's space and on what is already on screen.

**Why:** A use case the API cannot serve shows up at once, and every client can do the same things.
