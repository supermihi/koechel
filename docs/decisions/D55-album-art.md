---
title: "Album art: Cover Art Archive, downloaded at fetch, shown where an album is named"
tags: "#projection #api #ui #web"
summary: Front covers come from the Cover Art Archive, the owned edition's first, are downloaded at fetch, and appear exactly where an album is named.
---

**Context:** Albums and their recordings should show cover art. An album is a release group, but what is owned are editions of it.

**Choice:** The front cover of the earliest owned release that has one, else the one MB shows for the release group. The mirror says which image that is, so it is part of the snapshot and the choice is projection; only the images are downloaded, at fetch, outside the snapshot and not committed.

Clients show a cover wherever they name an album, so D46 also decides where there is none: not on the rows within the album. A recording on several albums shows a stack, earliest first, and all covers on hover.

**Rejected:**
- *The release group's cover first:* it is more often the canonical one, but the shelf should look like mine. Worth revisiting if reissues turn out ugly.
- *Downloading on first view:* the server would need network access, and covers would not work offline.
- *Embedded art and `folder.jpg`:* files are not linked to releases before they are identified (D38). They can become a further source.
- *Only the first album's cover on a recording:* hides that it is on several.
