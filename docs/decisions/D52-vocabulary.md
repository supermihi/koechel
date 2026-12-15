---
title: "Vocabulary: recordings, tracks, files; MB terms are prefixed"
tags: "#model #ui #dev"
status: accepted
summary: A recording is what Köchel lists (once a performance), a track is an MB recording, a file its physical source; MB's own terms are always marked as such.
---

**Context:** The UI showed both *performance* and *track*. For pop it should show neither distinction (POP-ALB), while classical listeners speak of recordings ("Gould's 1981 recording").

**Choice:** One vocabulary, in code, schema, API, clients and docs alike:
- *recording*: the unit of results, detected from runs of tracks (D12); formerly *performance*.
- *track*: an MB recording, the music of one track, once however many copies are owned (D21, D39). Where it sits on a medium is its *position*.
- *file*: the physical source of a track.
- MB's own concepts carry an MB prefix wherever Köchel names them: *MB recording*, *MB track*, `MbTrack`, `mb_recording_id`. Snapshots and queries against the mirror keep MB's names: they are MB's data.
- *Performer* and the performing roles keep their names.

**Rejected:** *performance* in the UI ("17 performances" for *Abbey Road*); a term in the UI only (every client and test would translate); *version* (odd for a song that exists once), *piece* (that is the work), *track* (a symphony recording spans four) as the neutral term; MB's meanings unprefixed (they collide with Köchel's).

**Why:** One word that reads right for a song and for a symphony; an MB term is recognizable wherever it appears.
