---
title: "The server merges identical artist groups; clients leave out what the context says"
area: api
status: accepted
summary: Sibling groups by composer or performer with the same results are one group with several keys; what a line repeats is up to each client (D46).
---

**Context:** Grouped results repeated themselves (GROUP-LEAN): under *Abbey Road — The Beatles* the row named the Beatles again, and its details named the song and the album. Grouping by artist repeated identical groups, such as one per composer of a song or one per performer of a concerto. The TUI and the web each implemented all of this and drifted apart.

**Choice:**
- The server merges sibling groups by composer or performer with the same performances into one group with several keys, *Lennon, McCartney*, where the first of them is.
- Albums are results of their own (D42) and stay apart. Works never share contents.
- Everything else is presentation, the clients' (D46): they leave out what the pills and enclosing headers say, and decide how the tree becomes lines. Clients may differ, as the web and the TUI serve different uses.

**Rejected:**
- *Merging in the clients* (the former choice): merging changes what the tree is, and two implementations drifted apart.
- *The server returns lines:* how many lines an entry takes, and what each holds, is the client's choice, even per screen size.
- *The server says where each credit is already named:* that depends on where the client shows it (pills scrolled away, details opened under a header), so the client's view would leak into the API.
- *Merging albums with the same matches:* an album header has its own count and tracklist.

**Why:** Merging is a fact about the results and has one home; what a line repeats depends on the view.
