<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/koechel-wordmark-dark.svg">
    <img alt="Köchel" src="assets/logo/koechel-wordmark.svg" width="280">
  </picture>
</h1>

<p align="center"><em>a Verzeichnis for the music you own</em></p>

Köchel lets you search and explore your digital music collection through a data model built around the *music* (works, performances, albums, recordings) rather than the products you bought. MusicBrainz is its data source; you don't edit tags.

It is in an early implementation phase: a query engine, an HTTP API, a CLI, a TUI and a web UI work on a test collection. Ingesting your own collection is not implemented yet.

**Read [docs/index.md](docs/index.md)** for what the project is about. Developer docs:

- [docs/stories/](docs/stories/): user stories and their status
- [docs/reference/](docs/reference/): how it works (search, data model, architecture)
- [docs/decisions/](docs/decisions/): why it works that way, and open questions
- [AGENTS.md](AGENTS.md): how we work, and what is documented where

## Running the CLI, TUI and web UI

You need a Rust toolchain (edition 2024, Rust ≥ 1.85). [mise](https://mise.jdx.dev/) is optional but recommended: `mise trust && mise install` installs the tools of `mise.toml`, and with mise [activated](https://mise.jdx.dev/getting-started.html) in your shell, they and the environment are set up in this directory.

### 1. Build a database

The test collection `mvp` (`testdata/mvp/instance.yaml`) comes with a committed MusicBrainz snapshot, so you don't need a MusicBrainz mirror:

```sh
cargo testdata rebuild     # → target/instances/mvp/kv.sqlite
```

Run it again after schema changes. A stale database fails with SQL errors such as `no such column`.

### 2. Point the binaries at it

Both binaries read the database from `--db <path>` or the `KV_DB` environment variable. `mise.toml` sets `KV_DB` to the `mvp` database, so with mise there's nothing more to do. Without it:

```sh
export KV_DB=$PWD/target/instances/mvp/kv.sqlite
```

For local overrides, such as another instance, create an untracked `mise.local.toml`.

### 3. Run

The cargo aliases `cargo kv` and `cargo tui` build and run the binaries from source.

**TUI** (`kv-tui`):

```sh
cargo tui                                  # in-process server on the database
cargo tui --server http://127.0.0.1:7878   # or against a running `kv serve`
cargo tui --pill artist:44b16e44-da77-4580-b851-0d765904573e   # start with pills (repeatable)
cargo tui --group composer,work            # start grouped; --hide-indirect: direct results only
```

Type to get suggestions. ↑/↓ moves through them and Enter turns one into a pill. Tab moves into the results, →/← opens and closes a group or row, Enter shows an album's tracklist or a performance's movements, and Esc goes back to the search field. Ctrl-G sets the grouping (`a`lbum, `w`ork, `c`omposer, `p`erformer, `n`one; several letters nest), Ctrl-D hides indirect results. Ctrl-Q quits. For example: type `rachma`, Enter, `concerto`, ↓ to No. 3, Enter.

**CLI** (`kv`):

```sh
cargo kv repl                                  # interactive: type `rachma`, `1`, `concerto`, `1`, `e 2`; `help`
cargo kv suggest rachma                        # suggestions for typed text
cargo kv results --pill artist:b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d
cargo kv results --text concerto --group composer,work   # as a tree
cargo kv performance <id>                      # an entity's contents; also album, artist, work
cargo kv --json results --text concerto        # JSON output
cargo kv serve                                 # HTTP API on 127.0.0.1:7878
cargo kv openapi                               # its OpenAPI spec
cargo kv --help
```

Both binaries are clients of the HTTP API (`kv serve`). By default they start a server in-process; `--server <url>` uses a running one instead, e.g. `cargo kv --server http://127.0.0.1:7878 results`.

The API is specified by [crates/api/openapi.json](crates/api/openapi.json) (OpenAPI 3.1), which a running server also serves:

```sh
curl -s localhost:7878/api/openapi.json | jq '.paths | keys'
```

**Web UI** (`web/`, needs [Deno](https://deno.com/), which mise installs):

```sh
cd web && deno install     # once, and after dependency changes
cargo kv serve             # in one terminal: the API
cd web && deno task dev    # in another: Vite dev server with hot reload, open the URL it prints
```

The dev server proxies `/api` to `http://127.0.0.1:7878`; set `KM_SERVER` to use another API server. To serve the built app from `kv serve` alone instead:

```sh
cd web && deno task build              # → web/dist
cargo kv serve --web web/dist          # app and API on http://127.0.0.1:7878
```

`deno task check` type-checks the app and `deno task test` runs its unit tests.

To get plain `kv` / `kv-tui` commands, install them with `cargo install --path crates/koechel` and `cargo install --path crates/tui`.

## Development

```sh
cargo test -p acceptance    # the stories as acceptance tests (over HTTP)
cargo kv openapi > crates/api/openapi.json   # after API changes (a test checks it)
cargo testdata fetch        # re-fetch the snapshot from a local MusicBrainz mirror; diff the result
                            # (needs MUSICBRAINZ_DATABASE_URL, e.g. in mise.local.toml; only on purpose)
```

`cargo testdata` takes `--instance <name>` for test instances other than `mvp` (`testdata/<name>/`).
