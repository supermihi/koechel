---
title: "Credits: closed roles; the track's artist credit decides main and side performers"
tags: "#model #search"
summary: One credit table with a closed role set; the track artist credit decides main and side performers, and side-only artists are not suggested.
---

**Context:** MB has many relationship types, at different entities, and pop releases list session players and band members like the main artists.

**Choice:** One credit table for works and recordings, with a small closed set of roles. Who is a main performer is decided by the track's artist credit. Rules: [data model](../reference/data-model.md#credits). No configuration: a changed heuristic costs a rebuild, and a counterexample becomes a noise entry plus a test.

Artists who are side performers throughout the collection are not suggested: they would crowd out the artists one collects. Rules: [search model](../reference/search.md#suggestions).

**Rejected:**
- *A `credited` role for artist credits:* it says that an artist is named, not what they did, and every client would derive who performs.
- *MB's `guest` attribute:* inconsistent (the Revolver horns and Billy Preston lack it).
- *Dropping non-credited performers:* loses jazz sidemen such as Coltrane on *Kind of Blue*.
- *A genre classification:* no MB data to base it on.
- *Only ranking side-only artists last:* they still fill the list.
- *Deciding side-only per query:* the same person is a sideman on one album and the leader of another (Coltrane).

**Why:** MB's classical style guide puts every main performer in the credit, while pop and jazz credit the band or leader: in the test instance, 1 of 376 performer links on classical releases points outside the credit, against all 147 on Abbey Road and Revolver. The rule is genre-neutral.
