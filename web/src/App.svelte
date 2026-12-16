<!-- The page: search field, toolbar, result list and a footer with key hints
     or a message. The selection state lives in the URL (D40). -->
<script lang="ts">
  import { onMount } from "svelte";
  import EntityMenu from "./components/EntityMenu.svelte";
  import ResultList from "./components/ResultList.svelte";
  import SearchField from "./components/SearchField.svelte";
  import Settings from "./components/Settings.svelte";
  import Toolbar from "./components/Toolbar.svelte";
  import Wordmark from "./components/Wordmark.svelte";
  import { AppState } from "./lib/state.svelte.ts";
  // Imported rather than linked in index.html, which the dev server serves
  // without resolving paths outside web/.
  import icon from "../../assets/logo/koechel-icon-24.svg";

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
      ? [["↑↓", "move"], ["→", "open"], ["←", "close"], ["Enter", "tracks"], ["Esc", "search"]]
      : app.suggestions.length > 0
        ? [["↑↓", "choose"], ["Enter", "pick"], ["Esc", "close"], ["Tab", "results"]]
        : [["⌫", "drop pill"], ["Tab ↓ Enter", "results"]],
  );
</script>

<svelte:head>
  <link rel="icon" type="image/svg+xml" href={icon} />
</svelte:head>

<EntityMenu {app} done={() => tree?.focus()} />

<svelte:window onkeydowncapture={() => (app.message = null)} />

<div class="flex h-full flex-col bg-paper text-ink">
  <header class="space-y-3 border-b border-line bg-surface px-6 pt-4 pb-3">
    <!-- The subtitle on the wordmark's baseline: the image sits on the line's
         baseline (not Tailwind's default "middle"), and the wordmark's own
         baseline is 6% of its height above the image's bottom edge. -->
    <div class="flex items-baseline gap-3">
      <h1><Wordmark class="inline h-7 w-auto align-baseline translate-y-[6%]" /></h1>
      <span class="text-sm tracking-wide text-muted">a <span class="font-display text-[1.12em] font-semibold tracking-normal text-accent">Verzeichnis</span> for <span class="font-display text-[1.12em] font-semibold tracking-normal text-brass">your</span> music</span>
      <span class="ml-auto self-center"><Settings {app} /></span>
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
