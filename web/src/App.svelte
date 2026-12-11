<!-- The page: search field, toolbar, result list and a footer with key hints
     or a message. The selection state lives in the URL (D40). -->
<script lang="ts">
  import { onMount } from "svelte";
  import ResultList from "./components/ResultList.svelte";
  import SearchField from "./components/SearchField.svelte";
  import Toolbar from "./components/Toolbar.svelte";
  import Wordmark from "./components/Wordmark.svelte";
  import { AppState } from "./lib/state.svelte.ts";

  const app = new AppState();
  let input: HTMLInputElement | undefined = $state();
  let tree: HTMLDivElement | undefined = $state();
  let inResults = $state(false);

  onMount(() => {
    app.load(location.search);
    input?.focus();
    const back = () => app.load(location.search);
    addEventListener("popstate", back);
    return () => removeEventListener("popstate", back);
  });

  const hints = $derived(
    inResults
      ? [["↑↓", "move"], ["→", "open"], ["←", "close"], ["Enter", "details"], ["p", "play"], ["Esc", "search"]]
      : app.suggestions.length > 0
        ? [["↑↓", "choose"], ["Enter", "pick"], ["Esc", "close"], ["Tab", "results"]]
        : [["⌫", "drop pill"], ["Tab ↓ Enter", "results"]],
  );
</script>

<svelte:window onkeydowncapture={() => (app.message = null)} />

<div class="flex h-full flex-col bg-paper text-ink">
  <header class="space-y-3 border-b border-line bg-surface px-6 pt-4 pb-3">
    <div class="flex items-end gap-3">
      <h1><Wordmark class="h-7 w-auto" /></h1>
      <span class="pb-0.5 font-display text-sm text-muted italic">a Verzeichnis for the music you own</span>
    </div>
    <SearchField {app} bind:input toResults={() => tree?.focus()} />
    <Toolbar {app} />
  </header>

  <main class="min-h-0 flex-1" onfocusin={() => (inResults = true)} onfocusout={() => (inResults = false)}>
    <ResultList {app} bind:tree toSearch={() => input?.focus()} />
  </main>

  <footer class="flex h-8 items-center gap-4 border-t border-line bg-surface px-6 text-xs">
    {#if app.message}
      <span class={app.message.kind === "error" ? "text-danger" : "text-owned"}>{app.message.text}</span>
    {:else}
      {#each hints as [key, what]}
        <span><kbd class="rounded border border-line bg-sunken px-1 font-mono text-[11px] text-ink">{key}</kbd> <span class="text-faint">{what}</span></span>
      {/each}
    {/if}
  </footer>
</div>
