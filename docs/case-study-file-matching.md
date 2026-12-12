# Case study: matching a real collection

Tags of one personal collection (25,018 audio files in 2,754 directories), checked against an MB mirror in December 2026. Basis of [D43](decisions/D43-matching-files-to-releases.md).

## What the tags contain

| | files | recording ID | release ID | disc ID |
|---|---|---|---|---|
| classical, filed by work | 8,412 | 87% | 4% | 70% |
| classical albums | 753 | 76% | 10% | 50% |
| pop, rock, jazz | 10,256 | 95% | 9% | 24% |
| unsorted | 2,927 | 7% | 7% | 33% |
| children's records, audiobooks | 2,670 | 15% | 13% | 18% |

- The scan recognized 18,257 valid IDs in `musicbrainz_trackid` and its equivalents: 18,142 are recordings (2,686 of them merged), none are tracks, 115 are unknown.
- 1,397 files have a track MBID. At least 22,173 have an `omg_id`, of which 17,870 occur in `.album` files.
- The 17,679 distinct recordings are on one release (2,711), 2 (1,711), 3–5 (5,334), 6–20 (5,506) or more than 20 (2,417).
- Of 747 distinct disc IDs, 300 span several directories. In pop, 4 of 836 directories have several album tags.
- 625 of 666 CDDB-format IDs have as many files as the track count encoded in the ID.
- 686 of 745 well-formed disc IDs (611 of 666 CDDB, 75 of 79 MB) are attached to a medium in MB.
- 159 MP3s have 8 hex digits in an ID3 comment described "ID3v1 Comment". Whether these are CDDB IDs is unknown.
- Of 12,767 FLACs, 540 lack the MD5 of their audio. 34 MD5s occur in two files each: the same audio exists at several paths.
- The inventory (D49) cannot read 319 files: 317 `.wma`, 2 `.wav`.

## What two simple signals recover

*Directory*: its files' recordings are exactly those of a whole release (`CD 1` etc. folded into the parent, single files ignored). *Disc*: the disc ID is on a medium with that many tracks, and at least 80% of them are confirmed by recordings.

| | directory | disc | either (files) |
|---|---|---|---|
| classical, filed by work | 16% | 47% | 51% (4,257) |
| classical albums | 44% | 28% | 56% (423) |
| pop, rock, jazz | 31% | 17% | 38% (3,943) |
| unsorted | 5% | 6% | 6% (174) |
| children's records, audiobooks | 13% | 10% | 15% (388) |
| total | 21% | 25% | 37% (9,185) |

- "Either" means at least one release fits. Often several editions do; for 119 discs they span several release groups.
- The disc signal finds a medium, not yet a whole multi-disc release.
- Not used: release and track IDs, durations, titles, AcoustID. So these are lower bounds.
- 400 pop directories (4,575 files) have recordings on every file but match no release exactly. Cause not examined; near-complete matches are the obvious next signal.
