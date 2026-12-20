# UI concepts

Each term is a control or display element, not a data-model entity.

**Search field** — The single text input. Typing shows the suggestion list. Picking a suggestion is optional: words not turned into a pill are *free-text words* ([search model](search.md)), and the result list updates as they are typed.

**Suggestion list** — Contextual popup in the search field that completes the word being typed. It shows entities with a name matching the last word, or the last few words together (longer matches first), that are consistent with the current pills and the other free-text words (picking one never yields an empty result). Picking one replaces exactly the words it matched with a pill; earlier words stay free text. Each suggestion shows name and entity type; a work also its composer, unless that is a pill, an album its artist credit. Opens only after a short typing pause (about 250 ms), so fast typing is not interrupted by popups.

**Pill** — A constraint in the selection state, shown inside the search field. Created by picking a suggestion; removable.

**Result list** — The results for the current pills and free-text words, as a flat list or, with a grouping, as a tree of group headers and rows. Updates live as they change. Order, groups and subsumption: [search model](search.md). Its title counts the albums, recordings, works, composers and performers it holds, and the indirect results (D53).

**Grouping switch** — Sets the list of group keys, outermost first. It lasts for the session, whatever the pills and words; initially there is no grouping (D46). In the web app, one pill per key, initially in the order composer, work, performer, album, which a key keeps when turned on; dragging reorders them. Each pill that is on has a button for its level's [order](search.md#order), and a fixed last pill, *recordings*, has the recordings' order (D56). The button opens a popover with the direction and the fields, the default marked; it shows the direction, dimmed while the level has its default, ascending. The TUI has no orders.

**Group header** — One group in the result list: an album (title, artist credit, year), a work (composer and title, as on its rows) or an artist, each with the total length of its matching recordings in the column of lengths (an album none of whose recordings matches: its own). Sibling groups by composer or by performer with the same recordings are one group naming all of them (*John Lennon, Paul McCartney*; D53), and a group whose only member is a group shares its header with it (*Abbey Road › Maxwell's Silver Hammer*), on every level (D46); each step of such a header shows its kind. An album of which only some recordings match says how many (n of m), the others show their number of recordings. Headers can be opened and closed, independently in each place where they appear; they start closed, except a single one at the top level. Changing the grouping keeps the selected entity and opens its parents.

**Divider** — Precedes the results of a level that lack its key and says so ("no work"; "no other performer", since pills are no keys), and the indirect results that follow direct ones ("indirect results").

**Indirect result** — Looks like a direct one, but comes last on its level, after a divider. A row that matches a word only by the title of an album says "via album …", except within that album.

**Result row** — One recording in the result list: composer and work title (*Composer: title* if the work is [composer-first](data-model.md#recordings), else *title – composer*; D46), main performers in artist-credit order, each with an icon for their role (a keyboard for a soloist or performer who plays only keyboard instruments) and role and instruments on hover, as many side performers as fit a line the row has anyway, and the number of the others ("with Bill Evans (piano) and 4 others"; D46), year, total length, and the albums it is on that neither its headers nor "via album" name ("on Abbey Road", "also on 2 albums"). On hover or when the row is selected, albums are named in full. Side performers, with their instruments, are named in full on hover, and in the TUI, which has none, when the row is selected. One recording owned on several albums is one row. A recording is a leaf: it has no chevron for opening. Albums are group headers, also in an ungrouped list (D53).

A line does not repeat what the pills and its enclosing headers say (D46):
- Artists that are pills or keys: under an Argerich pill, her rows show only conductor and orchestra.
- An enclosing album's artist credit and a work's composers, where they name exactly the row's performers or composers: under *Abbey Road — The Beatles* a song shows its composers but not the Beatles. A step of a header that would name only known artists is left out.
- An enclosing album's year.
- Under its work, a row shows only the performers, or the work if it has none. A row whose headers say everything shows only its length.
- A group with a single result looks like any other, unless the result would say nothing but its length: then it shares the header.

How many names fit is up to the client (screen size, configuration).

**Cover** — The front cover of an album, shown by the web app wherever it names one (D55): on an album's header, on a row for the albums it says the recording is on, and on an album suggestion. So a row within an album has none, unless it is also on others. Several covers are a stack of up to three, earliest album in front; hovering shows all of them, large and with their titles. A missing image is a placeholder.

**Track list** — The only details: a recording's tracks, shown in place by an action of their own and set off from the tree, so that they do not read as its children. Only a recording whose tracks say more than its row has one, and its row is marked so, where a group has its chevron but with a mark unlike it: several tracks, or one that is a part of the work (D53).

**Entity card** — Everything Köchel knows of one entity, in the web app, wherever a line names it and however it shows it: on the artists, works, albums and recordings a line names, on pills and on the tracks of a track list. It opens on hover after a delay and closes when the pointer is on neither the name nor the card. A right click, or a click in the card, pins it, so that it stays until Esc or a click outside. Its actions are icons below it, on hover too: *Add to search* (a magnifier) makes the entity a pill, if it can be one and is none; *Open in MusicBrainz* (the MB logo) opens its page in a new tab. Names in a card open that entity's card in its place, with a way back; there are no cards within cards. Text that stands for several entities (an album's artist credit, side performers, "also on 2 albums") opens a card that lists them to choose from.

The title of a recording is its recording: its card shows the recording's credits, albums and tracks, and below them the data of its work. Its actions are those of its work, or of its MB recording if it has none. A track's card is what its line holds; it opens its MB recording and cannot be added to the search.

**Files page** — The web app's page for ingestion ([files](files.md)), beside the search page, switched in its header; what it shows is in the URL's fragment (`#files`). Without music directories it only leads to the settings dialog. Otherwise it starts with the five steps into the music database, in order: *Scan*, *Match*, *Review* (confirming candidates and approving releases, below), *Fetch* and *Project*. Each says what it does, how far it is and why it cannot run, and has its button; the next step to take is marked and its button is the primary one. Which step is next follows from the counts of all files: no files, scan; files not matched as they are now, match; candidates or matched releases, review; more approved releases than the last fetch took, fetch; a fetch since the last projection, project. Below, a bar shows the files of the chosen directory, or of all, by part: in a candidate, by its best tier (the tiers a ramp of green, darkest the best evidence), in none, parked (hatched) and unreadable; a table below gives each part's files, length and size. Beside it, the subdirectories (at the top the roots, by name) with such a bar and the files left to do (not parked) of all, leading into them, and the candidates with a file in the directory, best evidence first, filtered by tier; a tier's evidence is its tooltip. A candidate opens in place, with its editions, each with its MB tracks and their files and why each file is taken for its track. Last, the releases of the collection, each matched one with its *Approve* button.

**Settings** — The preferences of the web app, behind a cog in its header and kept in the browser; below them, *Settings…* opens the settings dialog. *Album covers* sets their size in the results, or turns them off, also in the suggestions: the icon of the kind takes their place, and albums are named as without them. *Zen* leaves out all but the core data (D46):
- Side performers, and composers that would follow a title. Both are named in the card of the title instead (D46).
- The albums a row says it is on. Their covers stay, and "via album" does.
- All lengths: of recordings, albums, tracks and headers. (The cards keep theirs.)
- The counts in the result list's title.

A row whose headers say everything else keeps its albums, or without any its length, so that it is not empty.

**Settings dialog** — The settings kept by the server, from the cog on any page: a modal dialog. *Music directories* lists the roots, by name, path and number of files. A root is moved by giving its new path in place. Removing one is a step of its own: it says how many files Köchel forgets and that the files on disk are not touched, and asks to confirm with a button naming the root; if the root holds parks or files of releases, the server's answer says so, and a second button drops them (D38). A form adds a root, named by its last path component unless named otherwise. *Languages of names* shows the [languages](search.md#names) field, disabled.

## Look of the web app

One theme in the logo's colours (`web/src/app.css`). Components use semantic colour names only, and light or dark follows the system setting; the app has no switch of its own. Instrument Sans for text and titles, JetBrains Mono for numbers and keys, Fraunces (the wordmark's face) only for "Verzeichnis" and "your" in the subtitle. Fonts are bundled, as a local app should not call out.
