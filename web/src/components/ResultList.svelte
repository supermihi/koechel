<!-- The result list as a tree (ui.md), with the TUI's keyboard model: ↑/↓,
     PgUp/PgDn, Home/End move; → opens, ← closes or goes to the parent; Enter
     shows details; p plays. Esc and Tab go back to the search field, and so
     does typing. -->
<script lang="ts">
  import { tick } from "svelte";
  import type { AppState } from "../lib/state.svelte.ts";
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
        if (e.key === "p" && plain && app.selected) app.play(app.selected);
        // Typing in the result list goes to the search field.
        else if (e.key.length === 1 && plain) {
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

  const hint = $derived.by(() => {
    const hidden = app.results.hidden;
    if (hidden > 0) return `No direct results, ${hidden} indirect hidden.`;
    return app.pills.length === 0 && !app.text.trim() ? "Nothing owned?" : "No results.";
  });
</script>

<div
  bind:this={tree}
  role="tree"
  aria-label="Results"
  tabindex="0"
  class="h-full overflow-y-auto px-2 py-1 outline-none"
  aria-activedescendant={app.selected ? `line-${app.selected.path}` : undefined}
  {onkeydown}
  onfocus={() => (focused = true)}
  onblur={() => (focused = false)}
  onmousedown={() => tree?.focus()}
>
  {#if app.lines.length === 0 && !app.loading}
    <p class="p-4 font-display text-faint italic">{hint}</p>
  {/if}
  {#each app.lines as line, i (line.path)}
    <ResultLine {app} {line} selected={i === app.selectedIndex} {focused} />
  {/each}
</div>
