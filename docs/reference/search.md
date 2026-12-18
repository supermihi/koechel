# Search

How search behaves, in terms a user would understand. Stories must be consistent with it; if one is not, revise the model or the story.

## Search model

The collection is a graph of entities and relations. A *term* is a pill or a free-text word. A pill stands for one entity (an artist, work or album), a word for all entities with a matching name (see *Names*; D15), including recordings, which are no pills (D53).

A recording or album *matches* a term if a *qualifying path* leads to it from (one of) the term's entities. It is a result if it matches every term (D15).

| Term entity | to a recording | to an album |
|---|---|---|
| artist | credited on it; composer or lyricist of its work or of a work its tracks perform | an album artist of it, or derived: credited on all its recordings |
| work | is its root work or an ancestor of it | – |
| album | contains it | is it |
| recording | is it | – |

- These are the only paths. In particular not *artist → album → recording* (an album credit holds for some recording on it, not for each), not *recording → album* (a compilation is not a result because of one track), and not *movement → recording* (`concerto finale` finds nothing).
- The edges are the projected ones: band members folded, composers inherited down `parts` ([data model](data-model.md)).
- Only recordings and albums are results.
- Each term is tested independently of other terms and results, so adding one never adds a result.
- Suggestions offer an entity iff picking it leaves a result, except side-only artists (see *Suggestions*).

A recording *borrows* if for some word all qualifying paths come from an album (its title). An album pill does not make it borrow. Borrowing recordings are *indirect* results: see *Grouping*.

## Grouping

Results are grouped by a list of keys, empty for none (D41). Groups may overlap: a result appears in every group it belongs to, and once within the same parent.

| Key | Groups of a recording |
|---|---|
| album | the albums containing it; with an album pill, only that album |
| work | its root work |
| composer | its composers |
| performer | main performers: conductors, ensembles, soloists and performers. Pills are no keys. |

- A matching album is a group of its matching recordings wherever it is listed, grouped by album or not (D53).
- Grouped by album, the groups are the matching albums (*direct*) and the albums that only contain matching recordings (*indirect*). Whether an album is direct depends on the query only, not on enclosing groups (D53).
- Results without a key follow at the end of the level, grouped by the remaining keys.
- An album has only the album key. Without it in the grouping, an album is listed only if none of its recordings is listed as a direct result.
- Direct results rank above indirect ones; a group ranks by its best member, an indirect album below direct results, and lower still if it contains only borrowing ones.
- Within an album's group, a recording that borrows only from that album is direct: `abbey` lists *Abbey Road* with its 17 songs, none of them indirect.

## Order

Each level is ordered by its own field and direction (D56): the groups by a key, and the recordings, among which are the albums that are groups where results are not grouped by album. Rank comes first under any order: indirect results stay after direct ones. Unknown values come last in either direction, and ties keep the default order.

| Field | Of a group | Of a recording | Default of |
|---|---|---|---|
| name | an artist's name; a work's composers, then its title; an album's title | its composers, then its work's title | composers, performers, works |
| artist | an album's artist credit, then year and title | as *name* | albums |
| track order | as *name* | within an album group its tracklist, else as *name* | recordings |
| year | an album's year; else the earliest of its recordings | its year | |
| length | the total length of its recordings | its length | |
| count | the number of its recordings | none | |

Defaults are ascending.

**Subsumption**, ungrouped only: a matching album stands for a recording on it, which is then listed only in the album's group, if (a) the recording borrows, or the album is a pill, or (b) all the album's recordings match and it is a single track. Other matching recordings on the album are listed both in its group and on their own. Adding a word may therefore unfold a row out of a shown album, e.g. `beatles` → `beatles octopus`; the set of results still only shrinks.

## Names

An artist or work has one global *display name*: its primary alias for the first of the configured languages that has one (e.g. `de, en`), else the MusicBrainz name. Nothing is time-dependent: an orchestra has the same name on every track (D8).

*Searchable names* are the MB name, the aliases in the configured languages and all credited-as names, from relationships and artist credits. Locale-less aliases and sort names are not included (D8). All of an entity's searchable names are equivalent.

Albums are named by their release-group title and the titles of their owned releases, recordings without a work by their track. A recording of a work has no name of its own.

## Matching

- The text is split into words: maximal runs of letters and digits.
- Each word must be a prefix of some word of the name, in any order (D8). A word of digits must equal it.
- Case and diacritics never matter, in either direction. Letters that Unicode does not decompose (`ł`, `ß`, `ø`, …) are folded too.
- Mid-word fragments (`maninov`) do not match, typos are not tolerated, and spelling conventions such as `oe` for `ö` work only where MB has such an alias.

## Suggestions

Suggestions complete the *trailing* words of the text: for k from all words down to one, the artists, works and albums with a name that matches the last k words together and that co-occur with a result of the query without those words. An entity is listed once, for its largest k. Words under a cursor elsewhere are not completed.

*Side-only* artists are not suggested: those who are side performers wherever the collection credits them, with no other role on any recording or work and in no album's artist credit (D32). They still match as free-text words.

Within one k, artists that match only as side performers rank below the rest; then by number of results, then by name (D32).
