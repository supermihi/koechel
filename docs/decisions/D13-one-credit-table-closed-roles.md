---
title: One credit table, closed roles
tags: "#model"
status: accepted
summary: One credit table with a closed role set.
---

**Context:** MB has many relationship types, at different entities.

**Choice:** One credit table for works and performances, with a small closed role set enforced by a Rust enum and a CHECK. Producer, engineer etc. are dropped. An album's artist credit is its *album artists*, not credits.

**Rejected:** a `credited` role for artist credits of recordings and albums (it says that an artist is named, not what they did; see D32).

**Why:** One uniform join path.
