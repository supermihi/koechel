# Architecture

## Data flow

Added releases + MB source → subgraph → **project** → `kv.sqlite` → query engine → HTTP API → clients.

Projection reads the *subgraph* of the added releases from a *source* (`subgraph.rs`, D3): the mirror (`mirror.rs`), in one transaction, or an extract (`extract.rs`), raw JSON, one file per entity. The subgraph holds the owned releases, their tracks, linked works with all `parts` ancestors, and all referenced artists with aliases and band memberships; other relationships stay references. All model logic is in project (`project.rs`), which always builds `kv.sqlite` from scratch.

For a home, the source is the mirror. Adding releases reads and projects them as one background job (`ingest.rs`, D38); project can also be called alone. The added releases come from `collection.yaml`, the settings from `settings.yaml`. Projecting added releases and matching need the mirror.

`kv.sqlite` records the replication sequence it was projected from; it is *behind* when the source's current one differs (an extract's is the one recorded in it) and it has releases. While it is behind, adding is refused, also by the add job if the mirror replicated after the check; a *sync* (`sync.rs`, D3) projects into `kv.sqlite.sync` and compares the two databases table by table, by primary key (credits with their order; derived tables left out). Without differences, the new one replaces `kv.sqlite` at once; otherwise it is pending, and adding waits, until accepted. The pending file outlives the server. Project alone is a sync if what it read is ahead of `kv.sqlite`. The server checks the sequence only when asked.

Adding also downloads the albums' cover images from the Cover Art Archive (D55, `covers.rs`) into a cache directory that is no part of the database. The server delivers them from there; a missing image is not an error for anything else.

Independent of that, **scan** records the user's audio files and their tags in `collection.sqlite` (D38, D49): table definitions in `collection.sql`, scan and coverage report in `collection.rs`, tag reading in `tags.rs`. Roots come from `settings.yaml`, parks from `collection.yaml` (`collection_file.rs`); parked paths (D51, `parking.rs`) are scanned like all others. Scanning needs neither MB nor `kv.sqlite`.

**match** compares the inventory with the MB mirror and stores *candidates* in `collection.sqlite`, releases that sets of files could belong to ([files](files.md), D43): the rules in `matching.rs`, what is read from MB in `mbdata.rs`, running and storing in `candidates.rs`. Viewing candidates does not need the mirror. Identifying one adds its release to `collection.yaml`, where it is then added to the music database (`releases.rs`). *Update* runs a scan and then a match as one background job (`ingest.rs`).

## Crates

| Crate | Contents |
|---|---|
| `koechel` | inventory, matching, MB sources, projection, query engine, server (`kv serve`); the binary `kv`, which connects the terminal clients to it |
| `api` | wire types and the blocking client |
| `term` | the terminal clients, API clients only: the query, `inventory`, `match`, `release` and `project` commands of `kv`, `kv repl`, `kv tui` (keyboard model in `tui/app.rs`), and the outline of results they print |
| `testdata` | test instances; `cargo testdata fetch\|rebuild` |
| `acceptance` | all acceptance tests, against the `reference` instance |

## API

The search API is stateless: every request carries the whole selection state and gets complete results, without pagination. Queries are `POST`, entities `GET` by kind and id (D27). Reads take path and query parameters; writes take one JSON body, options included; responses are JSON, errors an `ErrorBody`. A *row* is a result's summary addressing an entity. The inventory API (`/api/inventory`) changes durable state; a scan is started, then polled. So are a match (`/api/match`), whose outcome is at `/api/candidates`, adding releases (`/api/releases/add`), and a sync (`/api/sync`); a projection (`/api/project`) answers when done. The reference is the generated spec, `crates/api/openapi.json` (D27).

## Clients

`kv`, `kv repl` and `kv tui` are API clients. By default they serve the database in-process over real HTTP; `--server` uses a running server. Session state lives in the client; every `kv` call is self-contained.

## Test instances

A test instance is a collection whose owned releases are written by hand and whose MB extract is committed. `testdata/<name>/instance.yaml` lists owned releases and settings; each entry's `why` states what it exercises (D6). `media:` trims a release in the extract and does not affect ownership (D38).

The `testdata` crate supplies an instance's owned releases and settings: `fetch` reads their subgraph from the mirror into `testdata/<name>/extract/`, `rebuild` projects the extract into `target/instances/<name>/kv.sqlite`. The acceptance tests rebuild `reference` into a database of their own and serve it over HTTP; those of adding serve a home whose source is that extract, or a copy of it that a test lets replicate by raising its sequence and editing entities.

`testdata/audio/` holds tiny audio files for the inventory tests, which give every test its own home. `testdata/matching/extract.json` is what the matching tests know of MB, recorded by `cargo testdata extract`.
