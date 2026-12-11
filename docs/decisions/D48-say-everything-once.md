---
title: "A line says only what its headers do not; identical and lone groups share a header"
area: clients
status: accepted
summary: Lines leave out what pills and enclosing headers say; identical artist siblings and single-child chains share a header.
---

**Context:** Grouped results repeated themselves (GROUP-LEAN): under *Abbey Road — The Beatles* the row named the Beatles again, and its details named the song and the album. With several keys a narrow search became a chain of single-child groups, and grouping by artist repeated identical groups, such as one per composer of a song or one per performer of a concerto.

**Choice:** All of this is presentation of the server's tree (D42), done by the clients' outline.
- A line leaves out what the pills and its enclosing headers say. An artist key or pill is known alone. An album's credit and a work's composers are known together, and only where they name exactly the artists they are among, so that a duo album does not hide one of the two on a solo track. Album years, the enclosing album in details, and a single recording named like its work are left out too.
- Sibling groups by composer or performer with the same performances share one step, *Lennon, McCartney*. Albums are results of their own (D42) and stay apart. Works never share contents.
- A group whose only member is a group shares its header with it, on every level: *Abbey Road › Maxwell's Silver Hammer*.
- A row under a header that says everything shows only its length.

**Rejected:**
- *Replacing a group that has a single performance by the performance's row* (R1): only below the top level, because at the top it would mix headers and rows (WORKS-COMPOSER, D46). The difference between top and inner levels would be confusing, and the remaining single-child level comes from keys the user chose.
- *Merging albums with the same matches:* an album header has its own count and tracklist.
- *Hiding an album credit's artists wherever they appear:* the row of one composer on a two-composer album would no longer say which one.
- *Naming the known performers anyway when a row would be empty:* it repeats what the header says.

**Why:** A narrow search stays as short as the information in it, whatever the grouping, and the rules need nothing from the server beyond structured credits.
