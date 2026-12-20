# Files

How audio files become owned releases (D38). There are three layers: the *inventory*, what is on disk; *candidates*, what it could be; the *review*, what the user decided. The first two are in the collection database `collection.sqlite`, the review in the collection file `collection.yaml` next to it, with `settings.yaml`. Files are never written to or moved.

## The collection file

`collection.yaml` holds the parks and the releases of the collection: per release its MBID, its state and its files, each with the MBID of its MB track. A path in it is relative to a root, `<root name>/<rest>`. `settings.yaml` next to it holds the roots, by name, and the settings of the music database (the `languages` of names) (D38). Köchel reads both at every request, so a hand edit takes effect at once, and writes them whole, without their comments. A `collection.yaml` that still holds roots and settings is read as long as there is no `settings.yaml`.

The title and artist of a release come from MB: identifying stores them in the collection database, and a match looks up those missing. A database whose version differs is rebuilt empty, and the next scan and match refill it.

## Inventory

- The inventory covers *roots*: directories with a fixed name (D38). A root given a new directory is moved there; its files, parks and releases follow, and the next scan finds them unchanged. A removed root's files are forgotten; one holding parks or files of releases is removed only when forced, which drops them, a release as a whole.
- A file is identified by its path (D49). A retagged file stays the same, a moved one becomes a missing and a new one.
- All textual tags are stored as they are in the file; which IDs they contain is derived when reading. Formats that cannot be read are recorded as unreadable.
- A scan reads a file again only if its size or modification time changed, or on request. Files that vanish are marked missing, never deleted. A root that is unavailable or suddenly empty fails the scan.

## Candidates

A candidate is a set of files and an MB release they could be, with a mapping of files to MB tracks (D43). Every audio MB track needs a file of its own; data and video MB tracks don't count.

Release IDs, disc IDs, MB recording IDs and directories nominate releases. A file can be in several candidates, and contradicting IDs are all followed. Merged MBIDs are resolved, unknown ones counted and ignored.

The *strength* of a candidate is what the user sees of its evidence, and it decides nothing (D43): *unique*, one release fits, and the evidence points to it rather than to any other edition; *ambiguous*, several fit equally well. Per edition, the user sees all the ways the files point to it, its *grounds*, also those of weaker tiers, a directory with nothing but its files among them; per MB track, why its file is taken: MB track ID, MB recording ID, or position and duration.

Underneath, the kind of evidence that nominates a release, its *tier*, orders the candidates within a strength and the editions within a candidate. An edition has the best tier by which it is found; a candidate is ambiguous (tier D) if several editions share the best one:

| Tier | Evidence |
|---|---|
| A | release or MB track IDs, all MB tracks covered: files are mapped by MB track ID, otherwise by MB recording ID, among the files with the release's ID or one of its MB tracks' |
| B | disc IDs: every medium has one with its number of MB tracks, and each MB track is confirmed by MB recording ID, or by position and duration (±3 s). A differing MB recording ID is shown as a conflict |
| C | MB recording IDs, joined across all directories, cover exactly one release completely. Releases with fewer than 5 MB tracks need a directory with nothing else. Dropped if its files are part of a larger candidate |
| D | several editions fit the same files equally well. Editions that fit the same files are always one candidate, best evidence first |
| E | incomplete coverage, or text / AcoustID only |

Matching is a pure function of the inventory and MB, and each match replaces all candidates, so nothing may refer to their IDs. What is shown of MB is copied, so viewing candidates needs no mirror.

## Releases

A release of the collection is *identified* or *added* (D38).

- Identifying a candidate's files as one of its editions takes that release into the collection, identified, with the candidate's file for each of its MB tracks. A release, and a file, is in the collection once.
- The files of a release are left out of matching, and candidates with one are dropped.
- Adding a release takes it into the music database: fetch writes what `snapshot/` next to `collection.yaml` lacks of the added releases' subgraph, leaving what is there as it is (D3), and project replaces `kv.sqlite` by the projection of the added releases. A release is *searchable* once it is in `kv.sqlite`. Searches see the new database only when it is complete.
- Undoing an identification or an addition is editing `collection.yaml`.

## Parking

Parking means "propose nothing for this until I say so" (D51). It is a review decision, and reversible.

- A park is a path, of a file or directory, with an optional note. Everything below it is parked; nothing in a parked directory can be unparked by itself. Parks below stay when a directory is parked or unparked, unless asked to clear them.
- Scans ignore parks, so unparking takes effect at once. Coverage counts parked files separately.
- Matching uses parked files neither as evidence nor for completeness. Candidates with files parked later are hidden until they are unparked.
- Parking a directory does not affect the files of releases in it.
- A park on a file does not follow it when moved.
