---
title: A single pop song
tags: "#search"
status: partial
summary: Find one song by free text from its title and artist.
missing: acceptance tests (the query works on the test instance); the song expands to its details as if they were its children (D53)
---

I want to find and play a single song I know to exist only once in my collection, say _Octopus's Garden_ by the Beatles. I expect that typing _Octopus_ and _Beatles_ into the search bar (without confirming any auto-completion) is sufficient to restrict the result set to this one item.

**Related data**:
- MB recording `15127932-c879-466e-b0f8-a1c5022d16e7`, the one I own
through release `e50d234a-3737-4f57-a363-0ce3b083d80f`.

## Acceptance criteria

- `maxwel` lists _Maxwell's Silver Hammer_ as one line with nothing below it. Its details (the album and position, George Martin as side performer) are visibly not its children.
