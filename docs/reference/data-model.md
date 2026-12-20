# Data model

Köchel's model is a deterministic projection of owned releases and MusicBrainz, rebuilt from scratch (D3). MusicBrainz is the source, not the schema. Tables: `crates/koechel/src/schema.sql`; derivation: `project.rs`.

## Entities

These terms mean the same in code, schema, API, clients and docs. MB's own concepts carry an MB prefix wherever Köchel names them (*MB recording*, *MB track*, `MbTrack`, `mb_recording_id`), since its *recording* and *track* are different things; snapshots and queries against the mirror keep MB's names.

| Entity | Is |
|---|---|
| artist | an MB artist |
| work | an MB work; works form a hierarchy through `parts` links |
| album | an MB release group of an owned release |
| release (*product*) | an owned MB release, always owned as a whole (D38) |
| track | an MB recording: the audio of a song or movement, on any number of releases |
| position | an MB track: where a track is on an owned release (disc, position) |
| recording | derived: the tracks that together perform one work, or one song; the unit of search results |
| file | the physical source of a track |

Two owned editions of one album are one album. Its name, artist credit and year are the release group's, and its *album artists* are the artists of that credit, except Various Artists and [unknown]; its tracklist is that of the earliest owned release. Its cover is the front cover of the earliest owned release that has one, else the one MB shows for the release group (D55). A box set is an album like any other.

## Works

The *work closure* contains all ancestors-or-self over all `parts` links. A work's *root* climbs `parts`, except `part of collection` (D12): a movement's root is the concerto, a single prélude's root is "10 Preludes, Op. 23". Of several parents, one it is a movement of comes first. Composers and lyricists are inherited down `parts`.

A part's *relative name* is its display name without a leading name of the ancestor ("I. Allegro ma non tanto" under the concerto); intermediate levels stay (D12).

## Recordings

Every track belongs to exactly one recording (D12). Detection (D12) walks each owned release in (disc, position) order. A position continues the current run iff

- its track has exactly one root work, the same as the previous position's, and
- it has the same *key performers*: conductors and ensembles, or all performers if there are none (before any distinction of main and side), and
- none of its works occurred earlier in the run, except on the previous position (one movement split over several tracks).

Runs that share a track are merged, so a recording owned on several albums is one. A track with no work, or with several roots (a medley), is a recording of its own without a work.

Identity is a hash of the sorted track MBIDs. Year is the earliest date of an MB `performance` relationship, length the sum of the tracks'.

An excerpt is a recording of the root work and is titled as such.

A work is *composer-first*, i.e. known by its composer as classical works are (D46), if it is the root of an owned recording for which

- the artist credit of an MB track of it, on an owned release, names one of its composers, and
- none of its composers is one of its main performers or a member of one.

## Credits

One table for works and recordings with a closed set of roles (D32):

| Role | From |
|---|---|
| `composer` | work: composer, writer |
| `lyricist` | work: lyricist, librettist |
| `conductor` | track: conductor |
| `ensemble` | track: performing orchestra; instrument, vocal or performer on a group, orchestra or choir |
| `soloist` | track: instrument, vocal or performer on a person, if the recording has a main conductor or ensemble |
| `performer` | the same, if it has none; or a *performer by credit* (below) |
| `side` | a performer who is not *main* |

Other relationships (producer, engineer, …) are dropped.

**Main and side performers** are decided per track by its artist credit (D32). A performer named in the credit is *main*. A `member of band` of a group named in it is *folded*: no credit of their own. Anyone else is *side*. If the credit names none of the performers, directly or by membership, all are main. An artist who is main on any track of a recording is not also side.

An artist in a track's artist credit (except Various Artists and [unknown]) who is main on no track of the recording by a relationship is a *performer by credit*, such as a band whose members are folded or a jazz leader, unless they are a composer or lyricist of its works: classical credits often name the composer. If that leaves the recording without main performers, the composers and lyricists in the credit are performers by credit too.

A recording has the union of its tracks' credits, plus composers and lyricists of its works. Their order is the display order: main performers in artist-credit order, main performers outside the credit (soloist, conductor, ensemble, performer), side performers, then composers and lyricists. Its main performers are those with a performing role; clients decide whom to show (D27).

## The `path` bridge

`path(result, term)` materializes the qualifying paths of the [search model](search.md) (D15). Albums do not pass credits down to their recordings. An album's derived credits (artists credited on *every* recording on it) exist only here, not in the credit table.
