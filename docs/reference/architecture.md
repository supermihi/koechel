# Architecture

## Principles

- **API first** (D27): every user interaction goes through the HTTP API, so the API fulfils every use case by construction. A use case starts as an endpoint; clients and acceptance tests use only the API. A use case it cannot serve is an API gap, not a client feature.
- **Simple, revisable choices:** the model is a projection, so changing a heuristic means rebuilding, not migrating data.
- **Gaps in MusicBrainz data are not blockers.** Users are assumed to complete it (e.g. missing work links or `parts` attributes) before ingesting. Heuristics may rely on it; fallbacks are optional.
- **Out of scope:** playback, performance and security, devices other than a desktop.

## Data flow

Owned releases + MB mirror → **fetch** → snapshot (raw JSON, one file per entity) → **project** → SQLite → query engine → HTTP API → clients.

Only fetch and match need the mirror (D3). It includes owned releases, their tracks, linked works with all `parts` ancestors, and all referenced artists with aliases and band memberships; other relationships stay references. All model logic is in project.

Fetch also downloads the albums' cover images from the Cover Art Archive (D55, `covers.rs`) into a cache directory that is no part of the snapshot or the database. The server delivers them from there; a missing image is not an error for anything else.

Independent of that, **scan** records the user's audio files and their tags in the durable `collection.sqlite` (D38, D49): table definitions in `collection.sql`, scan and coverage report in `collection.rs`, tag reading in `tags.rs`. Parked paths (D51, `parking.rs`) are scanned like all others. Scanning needs neither MB nor `kv.sqlite`.

**match** compares the inventory with the MB mirror and stores *candidates* in `collection.sqlite`, releases that sets of files could belong to ([files](files.md), D43): the rules in `matching.rs`, what is read from MB in `mbdata.rs`, running and storing in `candidates.rs`. Viewing candidates does not need the mirror.

## Crates

| Crate | Contents |
|---|---|
| `koechel` | inventory, matching, fetch, projection, query engine, server (`kv serve`); the binary `kv`, which connects the terminal clients to it |
| `api` | wire types and the blocking client |
| `term` | the terminal clients, API clients only: the query, `inventory` and `match` commands of `kv`, `kv repl`, `kv tui` (keyboard model in `tui/app.rs`), and the outline of results they print |
| `testdata` | test instances; `cargo testdata fetch\|rebuild` |
| `acceptance` | all acceptance tests, against the `mvp` instance |

## API

The search API is stateless: every request carries the whole selection state and gets complete results, without pagination. Queries are `POST`, entities `GET` by kind and id (D27). Reads take path and query parameters; writes take one JSON body, options included; responses are JSON, errors an `ErrorBody`. A *row* is a result's summary addressing an entity. The inventory API (`/api/inventory`) changes durable state; a scan is started, then polled. So is a match (`/api/match`), whose outcome is at `/api/candidates`. The reference is the generated spec, `crates/api/openapi.json` (D27).

## Clients

`kv`, `kv repl` and `kv tui` are API clients. By default they serve the database in-process over real HTTP; `--server` uses a running server. Session state lives in the client; every `kv` call is self-contained.

## Test instances

A test instance is a collection whose owned releases are written by hand and whose snapshot is committed. `testdata/<name>/instance.yaml` lists owned releases and settings; each entry's `why` states what it exercises (D6). `media:` trims a release in the snapshot and does not affect ownership (D38).

The `testdata` crate supplies an instance's owned releases and settings to the two ingestion stages: `fetch` writes `testdata/<name>/snapshot/`, `rebuild` projects it into `target/instances/<name>/kv.sqlite`. The acceptance tests rebuild `mvp` into a database of their own and serve it over HTTP.

`testdata/audio/` holds tiny audio files for the inventory tests, which give every test its own collection database. `testdata/matching/extract.json` is what the matching tests know of MB, recorded by `cargo testdata extract`.
