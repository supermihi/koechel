<!-- The page: search field, toolbar, result list and a footer with key hints
     or a message. The selection state lives in the URL (D40). -->
<script lang="ts">
  import { onMount } from "svelte";
  import ResultList from "./components/ResultList.svelte";
  import SearchField from "./components/SearchField.svelte";
  import Toolbar from "./components/Toolbar.svelte";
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

<div class="flex h-full flex-col bg-stone-50 text-stone-900">
  <header class="space-y-3 border-b border-stone-200 bg-white px-6 pt-4 pb-3">
    <div class="flex items-baseline gap-3">
      <h1 class="text-lg font-semibold tracking-tight">Kapellmeister</h1>
    </div>
    <SearchField {app} bind:input toResults={() => tree?.focus()} />
    <Toolbar {app} />
  </header>

  <main class="min-h-0 flex-1" onfocusin={() => (inResults = true)} onfocusout={() => (inResults = false)}>
    <ResultList {app} bind:tree toSearch={() => input?.focus()} />
  </main>

  <footer class="flex h-8 items-center gap-4 border-t border-stone-200 bg-white px-6 text-xs">
    {#if app.message}
      <span class={app.message.kind === "error" ? "text-red-600" : "text-owned"}>{app.message.text}</span>
    {:else}
      {#each hints as [key, what]}
        <span><kbd class="font-semibold text-stone-700">{key}</kbd> <span class="text-stone-400">{what}</span></span>
      {/each}
    {/if}
  </footer>
</div>
