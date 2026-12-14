---
title: Grouped results say everything once
tags: "#ui"
status: complete
summary: However the results are grouped, nothing is repeated along the tree and no line stands for an identical neighbour.
---

I keep a grouping switched on while I search. When I narrow down to a single song, say _Maxwell's Silver Hammer_ by typing `maxwell`, grouped by album and with everything opened, I expect to read _Abbey Road_, _The Beatles_, the song title and the year once each. They should not be repeated in the performance row below the album or in the details below that.

The tree should also not be bloated by groups that tell me nothing new:
- A group whose only content is another group is one line, not two.
- Groups with exactly the same content are one line naming all their keys. Grouped by album › work › composer, _John Lennon_ and _Paul McCartney_ under _Maxwell's Silver Hammer_ are one group. The same goes for the conductor, orchestra and soloists of a concerto I own in one performance only, grouped by performer.

If I choose many grouping keys for a narrow search, I accept a few levels, but not a level for every key.

**Related data**:
- MB work `fe806a59-c401-3562-b1b1-60150b7da1f8`, _Maxwell's Silver Hammer_ by John Lennon and Paul McCartney
- MB recording `a92380e6-f10d-4407-aceb-5825b17fed5a`, the one I own on _Abbey Road_ (see POP-ALB)

## Acceptance criteria

- On the path from a top-level line down to a track (headers, row, details), no artist, title or year is shown twice.
- A group never has a single child group as its only content.
- No two sibling groups contain the same performances.
- `maxwell` grouped by album › work › composer, everything opened, shows one header line, one performance row and its track position.
