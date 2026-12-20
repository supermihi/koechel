# MusicBrainz observations

How MB data behaves, where that matters for heuristics.

- MB has no entity for a recording (its recordings are [tracks](data-model.md#entities)), and does not record which albums a box set contains ([case study](../case-study-box-sets.md)).
- **Classical artist credits** name every main performer (soloist, orchestra, conductor), following MB's style guide. **Pop and jazz credits** name the band or leader; musicians are only in relationships.
- Pop band members are individual `instrument`/`vocal` relationships; the band itself appears only in artist credits.
- `guest` is applied inconsistently, and `solo` is set unreliably.
- `member of band` covers both bands and orchestras; string quartets have artist type `Group`, like bands.
- One movement is often split over several MB tracks linked to the same work (Klavier Kaiser: Schumann Humoreske, Mussorgsky Bilder).
- Works can nest below movements (Prokofiev PC3, movement II: variations). The subgraph has ancestors only (D3), so they are in it only if an MB recording links them.
- Artists with non-Latin MB names may have aliases in only some languages (Gilels: `en`, no `de`).
- Historical names appear as credited-as names ("RSO Berlin").
- There is no canonical-recording flag, and genre tags are sparse on classical releases.

## MBIDs in file tags

- `musicbrainz_trackid` (ID3: `UFID:http://musicbrainz.org`, MP4/WMA: "MusicBrainz Track Id") holds a *MB recording* MBID, for historical reasons. The MB track MBID, which determines the release, is `musicbrainz_releasetrackid`.
- Old IDs may have been merged: resolve them through `recording_gid_redirect` (and `track_gid_redirect`).
- An MB recording is typically on several releases, so it does not determine one.
- iTunes appends the offsets to the CDDB ID (`<8 hex digits>+…`).
- Rippers write disc IDs in two formats: CDDB/FreeDB (8 hex digits, `cdtoc.freedb_id`; the last two are the MB track count) and MB (28 characters, `cdtoc.discid`). `medium_cdtoc` leads to the media. A CDDB ID is not unique, so it needs confirmation.
