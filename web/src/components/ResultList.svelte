<!-- The result list as a tree (ui.md), with the TUI's keyboard model: ↑/↓,
     PgUp/PgDn, Home/End move; → opens, ← closes or goes to the parent; Enter
     shows details. Esc and Tab go back to the search field, and so
     does typing. -->
<script lang="ts">
  import { tick } from "svelte";
  import type { AppState } from "../lib/state.svelte.ts";
  import { settings } from "../lib/settings.svelte.ts";
  import { link, primary } from "../lib/ui.ts";
  import ResultLine from "./ResultLine.svelte";

  let { app, tree = $bindable(), toSearch }: { app: AppState; tree?: HTMLDivElement; toSearch: () => void } =
    $props();

  let focused = $state(false);

  function onkeydown(e: KeyboardEvent) {
    const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
    switch (e.key) {
      case "ArrowUp": app.move(-1); break;
      case "ArrowDown": app.move(1); break;
      case "PageUp": app.move(-10); break;
      case "PageDown": app.move(10); break;
      case "Home": app.moveTo("first"); break;
      case "End": app.moveTo("last"); break;
      case "ArrowRight": app.right(); break;
      case "ArrowLeft": app.left(); break;
      case "Enter": app.enter(); break;
      case "Escape":
      case "Tab":
        toSearch();
        break;
      case "Backspace":
        if (app.text === "" && app.pills.length > 0) app.removePill(app.pills.length - 1);
        else app.setText(app.text.slice(0, -1));
        toSearch();
        break;
      default:
        // Typing in the result list goes to the search field.
        if (e.key.length === 1 && plain) {
          app.setText(app.text + e.key);
          toSearch();
        } else return;
    }
    e.preventDefault();
  }

  // Keep the selected line in view.
  $effect(() => {
    const path = app.selected?.path;
    if (path === undefined) return;
    void tick().then(() => document.getElementById(`line-${path}`)?.scrollIntoView({ block: "nearest" }));
  });

  // No query and nothing to list: the collection is empty.
  const empty = $derived(app.pills.length === 0 && !app.text.trim());
  $effect(() => {
    if (empty && app.lines.length === 0 && !app.loading && !settings.loaded) settings.load().catch(() => {});
  });
</script>

<!-- `relative`: the rows' absolutely positioned descendants (sr-only counts)
     are then clipped by this scroller instead of stretching the page. -->
<div
  bind:this={tree}
  role="tree"
  aria-label="Results"
  tabindex="0"
  class="relative h-full overflow-y-auto px-2 py-1 outline-none"
  aria-activedescendant={app.selected ? `line-${app.selected.path}` : undefined}
  {onkeydown}
  onfocus={() => (focused = true)}
  onblur={() => (focused = false)}
  onmousedown={() => tree?.focus()}
>
  {#if app.lines.length === 0 && !app.loading}
    {#if empty}
      <section class="mx-auto mt-[10vh] max-w-md space-y-3 text-center text-sm">
        <h2 class="text-base font-semibold">Your collection is empty</h2>
        {#if settings.loaded && settings.roots.length === 0}
          <p class="text-muted">
            Add the directories that hold your audio files. Köchel scans them, proposes the MusicBrainz release each album is, and makes
            the releases you approve searchable. It only reads your files, it never changes them.
          </p>
          <button class={primary} onclick={() => (settings.open = true)}>Add music directories…</button>
        {:else}
          <p class="text-muted">
            Scan, match and approve your music on the <a href="#files" class="text-accent {link}">Files</a> page, and it shows up here.
          </p>
        {/if}
      </section>
    {:else}
      <p class="p-4 text-faint">No results.</p>
    {/if}
  {/if}
  {#each app.lines as line, i (line.path)}
    <ResultLine {app} {line} selected={i === app.selectedIndex} {focused} />
  {/each}
</div>
