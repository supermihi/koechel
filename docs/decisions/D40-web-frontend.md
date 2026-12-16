---
title: "Web frontend: Svelte 5 and Ark UI, served by `kv serve`"
tags: "#ui #web"
status: accepted
summary: A Svelte 5 single-page app with Ark UI, types generated from the spec, served from the API's origin.
---

**Context:** The app will likely grow into an expert system, so it needs good component libraries; much of it is written by agents.

**Choice:** Svelte 5, strict TypeScript, Vite without SvelteKit, Tailwind, Ark UI for stock widgets (search field and result tree are our own), Deno. Types are generated from the spec. `kv serve` serves the built app, so app and API share an origin. The display rules of the TUI are ported to TypeScript, with unit tests.

**Rejected:**
- *Solid:* 2 is stable only since November 2026 with libraries behind, 1 has a migration ahead.
- *React:* most components, but heaviest.
- *The Rust display rules as WASM:* heavier build and download.

**Why:** Fast, stable API, well adopted; Ark UI has the same components for React and Solid, should we switch.
