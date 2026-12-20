---
title: Album art
tags: "#projection #api #ui #web"
status: complete
summary: Albums show their front cover, recordings those of the albums they are on.
missing:
---

I recognize my albums by their covers, and want to see them when I search and browse. A recording shows the covers of the albums it is on: the Argerich Rachmaninov 3, which I own on a CD and in the _Klavier Kaiser_ box, has both as a stack. Hovering shows all of them, large and with their titles.

Inside _Abbey Road_ I don't want to see the Abbey Road cover on every song: the album has said it. A recording that is also on another album shows only that one's cover.

**Related data**: the recordings of WP-ALL; for an album whose owned release has no front cover, _Kind of Blue_ in `reference`.

## Acceptance criteria

- An album's cover is that of my edition where the Cover Art Archive has one, else the album's from another edition.
- Covers are stacked earliest album first.
- A cover appears where an album is named, and nowhere else.
- Without the image, a placeholder takes its place.
