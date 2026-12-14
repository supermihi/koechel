---
title: "Web frontend: Svelte 5 and Ark UI, served by `kv serve`"
tags: "#ui #web"
status: accepted
summary: A Svelte 5 single-page app with Ark UI, types generated from the spec, served from the API's origin.
---

**Context:** D24 plans a TypeScript frontend after the TUI. The app will likely grow into an expert system, so it needs good component libraries; much of it is written by agents.

**Choice:**
- Svelte 5, strict TypeScript, Vite without SvelteKit, Tailwind, Ark UI for stock widgets. Search field and result tree are our own. Deno as runtime and package manager.
- Types generated from the spec (openapi-typescript), client openapi-fetch.
- `kv serve` serves the built app; in development Vite proxies `/api`.
- The display rules (`outline.rs`, credit helpers) are ported to TypeScript, with unit tests.
- The selection state is in the URL's query string.
- Desktop only for now.
- One theme from the logo's colours (`web/src/app.css`): components use semantic colour names only, and light or dark follows the system setting. Instrument Sans for text and titles, JetBrains Mono for numbers and keys, Fraunces (the wordmark's face) only for "Verzeichnis" and "your" in the subtitle, all bundled from Fontsource.

**Rejected:** Solid 2 (stable only since November 2026, component libraries behind, most examples are 1.x); Solid 1 (a migration ahead); React (most components, but heaviest); SvelteKit (nothing to render on a server); CORS headers (not needed on one origin); the Rust display rules as WASM (heavier build and download); display rules in the server (against D30); fonts from Google Fonts (a local app should not call out); a light/dark switch in the app (the system setting suffices); serif titles: Fraunces, the wordmark's face (heavy and wide at text size), and Source Serif 4 (a second face in every line looked restless); Inter (plain); JetBrains Mono for names too (a quarter wider, long titles truncate).

**Why:** Fast, stable API, well adopted; Ark UI has the same components for React and Solid, should we switch.
