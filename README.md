<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/koechel-wordmark-dark.svg">
    <img alt="Köchel" src="assets/logo/koechel-wordmark.svg" width="180">
  </picture>
</h1>

<p align="center">a Verzeichnis of <em>your</em> music</p>

Köchel lets you search and explore your digital music collection through a data model built around the *music* (works, recordings, albums, tracks) rather than the products you bought. MusicBrainz is its data source.

It is in an early implementation phase: a query engine, an HTTP API, a CLI, a TUI and a web UI work on a test collection. Of ingesting your own collection, only the inventory of your audio files is implemented.

**Read [docs/index.md](docs/index.md)** for what the project is about. Developer docs:

- [docs/stories/](docs/stories/): user stories and their status
- [docs/reference/](docs/reference/): how it works (search, data model, architecture)
- [docs/decisions/](docs/decisions/): why it works that way, and open questions
- [AGENTS.md](AGENTS.md): how we work, and what is documented where

## Running the CLI, TUI and web UI

You need a Rust toolchain (edition 2024, Rust ≥ 1.85). [mise](https://mise.jdx.dev/) is optional but recommended: `mise trust && mise install` installs the tools of `mise.toml`, and with mise [activated](https://mise.jdx.dev/getting-started.html) in your shell, they and the environment are set up in this directory.

### 1. Build a database

The test collection `reference` (`testdata/reference/`: `collection.yaml`, `settings.yaml`) comes with a committed MusicBrainz extract, so you don't need a MusicBrainz mirror:

```sh
cargo testdata rebuild     # → the home target/instances/reference/
```

Run it again after schema changes. A stale database fails with SQL errors such as `no such column`.

Album covers are not committed. To see them, download them once from the Cover Art Archive:

```sh
cargo testdata covers      # → $KOECHEL_COVERS (with mise: target/covers), else ~/.cache/koechel/covers
```

### 2. Point `kv` at it

`kv` keeps its data in one directory, the home: `collection.yaml` (your decisions: parks, releases; [files](docs/reference/files.md#the-collection-file)), `settings.yaml` (roots, languages), `kv.sqlite` (the music database) and `collection.sqlite` (the collection database, rebuilt from the rest). It is given by `--home <dir>` or `KOECHEL_HOME`, default `~/.local/share/koechel`. `mise.toml` sets `KOECHEL_HOME` to the `reference` instance, so that development does not touch your real collection, and with mise there's nothing more to do. Without it:

```sh
export KOECHEL_HOME=$PWD/target/instances/reference
```

To work on your own collection, unset the variable, which selects the default home `~/.local/share/koechel`: `env -u KOECHEL_HOME deno task serve` (fish: `set -e KOECHEL_HOME` lasts only until mise's next prompt hook). For other local overrides, create an untracked `mise.local.toml`.

### 3. Run

The cargo aliases `cargo kv` and `cargo tui` (for `cargo kv tui`) build and run `kv` from source.

**TUI** (`kv tui`):

```sh
cargo tui                                  # in-process server on the database
cargo tui --server http://127.0.0.1:7878   # or against a running `kv serve`
cargo tui --pill artist:44b16e44-da77-4580-b851-0d765904573e   # start with pills (repeatable)
cargo tui --group composer,work            # start grouped
```

The footer shows the keys that apply; the whole keyboard model is described at the top of [crates/term/src/tui/app.rs](crates/term/src/tui/app.rs). For example: type `rachma`, Enter, `concerto`, ↓ to No. 3, Enter.

**CLI** (`kv`):

```sh
cargo kv repl                                  # interactive: type `rachma`, `1`, `concerto`, `1`, `e 2`; `help`
cargo kv suggest rachma                        # suggestions for typed text
cargo kv results --pill artist:b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d
cargo kv results --text concerto --group composer,work   # as a tree
cargo kv recording <id>                      # an entity's contents; also album, artist, work
cargo kv --json results --text concerto        # JSON output
cargo kv serve                                 # HTTP API on 127.0.0.1:7878
cargo kv openapi                               # its OpenAPI spec
cargo kv --help
```

**Inventory** of your audio files (never written to), kept in the collection database; roots go to `settings.yaml`, parks to `collection.yaml`:

```sh
cargo kv inventory roots music=~/Music          # replaces the directories to scan, by name; without arguments, shows them
cargo kv inventory scan                        # --full reads all files, --errors lists unreadable ones
cargo kv inventory park ~/Music/Audiobooks     # leave alone until `unpark`; --note says why, `parked` lists
cargo kv inventory coverage ~/Music            # which IDs the files carry, per subdirectory
```

**Matching** files to MusicBrainz releases, read-only (needs `MUSICBRAINZ_DATABASE_URL`, about half a minute):

```sh
cargo kv update                                # scan, then match: what the web app's Update does
cargo kv match run                             # match alone; replaces all candidates
cargo kv match list ~/Music --strength unique   # strongest evidence first; ambiguous: several editions fit
cargo kv match show 17                         # releases that fit, and which file is which track
cargo kv match identify 17 --release <mbid>    # these files are this release (--release only if several fit)
```

**Into the music database**: add identified releases; reading them from MusicBrainz needs `MUSICBRAINZ_DATABASE_URL`:

```sh
cargo kv release list                          # the releases of the collection, identified or added
cargo kv release add <mbid>…                   # read the added releases from MusicBrainz and project them, then download covers
cargo kv project                               # the same without covers, e.g. after changing the languages
cargo kv sync --status                         # has MusicBrainz changed since? adding waits for a sync then
cargo kv sync                                  # sync: in use at once if the collection is unchanged, else pending
cargo kv sync --accept                         # put the pending sync in use
```

To try something on a real collection, use a throwaway home: `cargo kv --home <temporary dir> inventory …` (likewise the other commands). Inside `mise exec`, mise's `KOECHEL_HOME` overrides one set before, so give `--home`. `kv serve` and the search commands create an empty `kv.sqlite` if the home has none; `kv inventory` does not need it.

`kv` and its `repl` and `tui` are [clients of the HTTP API](docs/reference/architecture.md#clients). `--server <url>` uses a running server, e.g. `cargo kv --server http://127.0.0.1:7878 results`.

The API is specified by [crates/api/openapi.json](crates/api/openapi.json) (OpenAPI 3.1), which a running server also serves:

```sh
curl -s localhost:7878/api/openapi.json | jq '.paths | keys'
```

**Web UI** (`web/`, needs [Deno](https://deno.com/), which mise installs):

```sh
cd web && deno install     # once, and after dependency changes
cd web && deno task serve  # the API (cargo kv serve) and the Vite dev server with hot reload; open the URL it prints
```

`deno task dev` runs the Vite dev server alone, e.g. to restart `cargo kv serve` separately after Rust changes. The dev server proxies `/api` to `http://127.0.0.1:7878`; set `KM_SERVER` to use another API server. To serve the built app from `kv serve` alone instead:

```sh
cd web && deno task build              # → web/dist
cargo kv serve --web web/dist          # app and API on http://127.0.0.1:7878
```

`deno task check` type-checks the app and `deno task test` runs its unit tests.

To see the app in a browser without one at hand, e.g. for an agent, `deno task shot` takes a screenshot after a few clicks, with Playwright's headless Chromium, which reaches nothing but the local machine:

```sh
mise run browsers   # once per Playwright version: the browser it pins, into target/browsers
cd web && deno task shot 'http://127.0.0.1:7878/#files' ../target/shot.png 'role=button[name="Settings"]' 'text=Settings…'
```

To get a plain `kv` command, install it with `cargo install --path crates/koechel`.

## Development

```sh
cargo test -p acceptance    # the stories as acceptance tests (over HTTP)
cargo kv openapi > crates/api/openapi.json   # after API changes (a test checks it)
cargo testdata fetch        # re-fetch the extract from a local MusicBrainz mirror; diff the result
                            # (needs MUSICBRAINZ_DATABASE_URL, e.g. in mise.local.toml; only on purpose)
```

`cargo testdata` takes `--instance <name>` for test instances other than `reference` (`testdata/<name>/`).
