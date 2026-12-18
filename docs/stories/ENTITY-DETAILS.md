---
title: Know what I see
tags: "#ui #web"
status: partial
summary: Any name in the results shows the full data of its entity on hover, wherever and however the line displays it, and can be pinned to act on it.
missing: not reviewed in use; no acceptance test of the web app itself
---

The results leave out whatever a line already says (GROUP-LEAN) or the settings hide (ZEN). When a name makes me curious, I should not have to search for it or open MusicBrainz to find out: I point at it and see everything Köchel knows about that entity, however the current line happens to show it.

Pointing at a recording tells me its work, the work's composers, who performs, its tracks and the albums it is on. Pointing at one composer, or one side performer, of a row tells me about that person alone, not about the row.

I may want to act on what I see: add the entity to my search, or open it in MusicBrainz to fix it there (ENTITY-MENU). The actions are right below the details; a right click keeps them open. Names inside the details lead on to their own details, and I can go back.

## Acceptance criteria

- Every name of an entity shown in a result line, a pill or a suggestion shows the entity's details after a short delay on hover; a recording and a track of a track list count as entities, a group header does not.
- What the details show does not depend on the line: the same entity shows the same data in every grouping, with or without Zen.
- A name that the line shows on its own shows the details of that name alone, not of the row. Text that stands for several entities without naming them one by one (side performers cut to fit, "also on 2 albums") lists them in the card to choose from.
- An artist's details give, for each role, the number of works for a composer or lyricist and of recordings for any other role, with their total length; a work's give its recordings and their total length. A group header in the results shows the total length of its recordings.
- A track's details are what its line says: its title, the works it performs and its length. They need nothing fetched. _Open in MusicBrainz_ opens its MB recording.
- The details have a toolbar below them with the actions _Add to search_ and _Open in MusicBrainz_, also on hover. Right-clicking a name pins them. An entity that is no page of its own in MB (a recording) opens its work; what cannot be a pill does not offer _Add to search_.
- Names within details open the details of that entity in place, no cards within cards; a back action returns to the previous one.
- Moving the pointer from the name onto the details keeps them open.
