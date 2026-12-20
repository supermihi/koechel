# Köchel – The music organizer with classical music superpowers

## Where things are

Start every session by skimming the headers, not the files:

```sh
# stories: what it should do, and whether it does; decisions: why it is as it is; decisions/open: what is undecided
rg -N --heading --sort path '^(title|tags|status|summary|missing):' docs/{stories,decisions}
```

Stories and decisions carry tags in their header, to find those of an aspect:

```sh
rg -l '^tags:.*#ui' docs
```

Use only these, as many as apply:

- `#files`: from audio files to owned releases (inventory, matching, review, parking)
- `#projection`: from owned releases to the database (fetch, project)
- `#model`: entities, recordings, credits
- `#search`: matching, names, grouping, ranking
- `#api`: endpoints, wire types
- `#ui`: any client; add `#web`, `#tui` or `#repl` if it concerns that one in particular
- `#dev`: tests, docs, tooling, technology

Then read what the increment concerns: its stories, the decisions with its tags, and the page of `docs/reference/`:

- `search.md`: search model, names, matching, suggestions
- `data-model.md`: entities, recording detection, credits, `about`
- `ui.md`: UI vocabulary (search field, pill, result row, …)
- `architecture.md`: data flow, crates, API, clients, test instances
- `files.md`: inventory, matching files to releases, parking
- `musicbrainz.md`: how MB data behaves

How to build, run and test: `README.md`. Vision: `docs/index.md`. Principles every increment keeps: `docs/principles.md`.

## Working mode

- Iterative: the user names the next increment, you implement it, the user tests.
- **Escalate design decisions to the user before implementing them**, especially the data model (entities, relationships) and ingestion logic (how the model is derived from owned products + MB). Propose, recommend, wait. An increment that depends on a decision in `docs/decisions/open/` starts with that decision.
- **API first** (P1, D27): a new use case starts as an endpoint (`#[utoipa::path]` handler in `serve.rs`, wire types in `crates/api`). After API changes, regenerate the spec: `cargo kv openapi > crates/api/openapi.json` (a test fails while it is stale). The spec is the API reference: don't restate endpoints or wire formats in docs, and don't refer to docs or decisions in its descriptions.
- Acceptance tests assert stable properties only (D6); no shell scripts unless trivial.
- UI changes: look at them before handing over. `deno task shot` drives Playwright's headless Chromium (pinned by `web/package.json`, installed into `target/browsers` by `mise run browsers`) and screenshots the app after a few clicks; usage in `README.md`. It reaches only localhost, so use it rather than a system browser, which calls out to Google or Mozilla. Serve a throwaway home (`cargo kv --home target/… serve --web web/dist --addr …`) with copies of audio files, never the real ones.
- The repo is not `cargo fmt`-clean: don't reformat files.
- End of each iteration: update the documentation as below, then commit. The commit message is the handoff; there is no status file.

## Documentation

Every fact has exactly one home. Link to it instead of repeating it.

| Question | Home |
|---|---|
| What does Köchel always or never do, whatever the feature? | `docs/principles.md` |
| What should it do for the user, and does it? | `docs/stories/` |
| How does it work now? | `docs/reference/` (API: the OpenAPI spec; details: code comments) |
| Why this way, what was rejected? | `docs/decisions/` |
| What is undecided? | `docs/decisions/open/` |
| How do I build, run, test? | `README.md` |
| What changed, and when? | git log |

**Reference** describes what is true now, in the present tense: behaviour and concepts.
- No progress, plans, dates, history, test counts, or "new" / "currently" / "not yet". Something that does not exist is a story (or its `missing`), an undecided question is a decision in `docs/decisions/open/`.
- No rationale: cite the decision (`D32`).
- Nothing that the code or the spec already says better.
- Edit the affected passage in place, never append a change note.

Before writing a story or a decision, read the `index.md` of its directory: [stories](docs/stories/index.md), [decisions](docs/decisions/index.md).

## MusicBrainz

A MusicBrainz mirror is configured via `MUSICBRAINZ_DATABASE_URL`, set in `mise.local.toml` (untracked). If it is not reachable, ask the user.
