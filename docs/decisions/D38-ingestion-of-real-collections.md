---
title: Ingestion of real collections
tags: "#files #projection"
summary: Files are identified as releases, releases added to the music database, both by hand; the decisions live in a collection file, the machine's settings next to it.
---

**Context:** A large collection of audio files has to be mapped to MB releases, step by step, over a long time. The result is user data (P4).

**Choice:** Two signoffs, recorded in a collection file `collection.yaml`:
- *Identified:* the user picks which release, edition included, a set of files is, and which file is which MB track. *Candidates* (D43) propose them.
- *Added:* the user adds a release to the music database, later after seeing what it changes (D44). Only added releases are fetched and projected.
- The collection file holds what the files are: the releases, each with its state and its files, each file by the MBID of its MB track, and the parks (D51). Files are optional, e.g. for a record shelf. A test instance is a collection file (D6).
- What belongs to one machine, the roots and settings such as the languages of names, is in `settings.yaml` next to it, so that the collection file can be moved or synced as it is.
- Adding is one background job: *fetch* what the snapshot lacks (D3), then *project*; its status tells the phase and why it failed. Project alone stays available, e.g. after changing the languages.
- Undoing an identification or an addition is a hand edit of the collection file.
- *Roots:* a root is a fixed name and a directory; every path in the collection file is relative to a root. Changing a root's directory relocates it: all decisions follow. Removing a root that holds decisions (releases or parks) is refused unless forced, which drops them.
- The collection file lives in the home, next to `collection.sqlite`, which holds the *inventory* (D49) and the candidates, the projections of the collection file, a scan and a match (P4). The snapshot (D3) lives next to the collection file; whether it is tracked in git is up to the user.
- A release is owned as a whole; search and derivation never look below it. Missing files are flagged when identifying.
- A file links to an MB track by its MBID and nothing else. MB redirects merged track MBIDs; one that vanishes is found again by matching the files to their release, which is recorded once for all of them.

**Rejected:**
- *User decisions in a database* (`collection.sqlite`, `kv.sqlite`): P4.
- *A list by file*, the release derived from its MB tracks: both signoffs are about a release, which is owned as a whole; a list by file repeats its state, allows a half-added release, has no place for a release without files, and loses the release when MB drops a track.
- *Disc, position and MB recording per file*, as fallback when MB changes: the release suffices to match the files again.
- *Title and artist in the collection file*, for its reader: the paths say what a release is; clients get the names from the collection database.
- *Writing release and track IDs into the files' tags:* P2.
- *Rejecting a candidate:* matching the files elsewhere removes it; if no candidate is right, the files are parked with a note.
- *Fetch and project as separate steps for the user:* one is never wanted without the other; the job's phases keep it debuggable.
- *Matched / approved, confirmed:* the words were mixed up in use.
- *One signoff:* identifying can go in batches, adding is to show the diff; a release without files needs no identification.
- *Roots as bare absolute paths:* a moved collection (mount point, NAS, another machine) would orphan all decisions and need a full rescan.
- *Checking that a relocated root holds the known files:* the user knows where the music is; a wrong directory shows as missing files and is undone by setting it back.
- *Keeping the decisions of a removed root as orphans:* state that nobody sees.
- *The directory as the unit of work:* a classical directory is often a recording, and a release spans several ([case study](../case-study-file-matching.md)).
