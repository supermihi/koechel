<!-- The page: search field, toolbar, result list and a footer with key hints
     or a message. The selection state lives in the URL (D40). The fragment
     `#files` shows the files page instead (INGEST-DASH). The settings
     dialog opens from the cog on either. -->
<script lang="ts">
  import { onMount } from "svelte";
  import EntityCard from "./components/EntityCard.svelte";
  import Icon from "./components/Icon.svelte";
  import FilesPage from "./components/FilesPage.svelte";
  import ResultList from "./components/ResultList.svelte";
  import SearchField from "./components/SearchField.svelte";
  import Settings from "./components/Settings.svelte";
  import SettingsDialog from "./components/SettingsDialog.svelte";
  import Toolbar from "./components/Toolbar.svelte";
  import Wordmark from "./components/Wordmark.svelte";
  import { parseView } from "./lib/ingest.ts";
  import { IngestState } from "./lib/ingest.svelte.ts";
  import { AppState } from "./lib/state.svelte.ts";
  // Imported rather than linked in index.html, which the dev server serves
  // without resolving paths outside web/.
  import icon from "../../assets/logo/koechel-icon-24.svg";

  const app = new AppState();
  const ing = new IngestState();
  let input: HTMLInputElement | undefined = $state();
  let tree: HTMLDivElement | undefined = $state();
  let inResults = $state(false);
  let files = $state(parseView(location.hash) !== null);

  onMount(() => {
    app.load(location.search);
    input?.focus();
    const back = () => app.load(location.search);
    const page = () => (files = parseView(location.hash) !== null);
    addEventListener("popstate", back);
    addEventListener("hashchange", page);
    return () => {
      removeEventListener("popstate", back);
      removeEventListener("hashchange", page);
    };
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

<SettingsDialog />
{#if !files}<EntityCard {app} done={() => tree?.focus()} />{/if}

<svelte:window onkeydowncapture={() => (app.message = null)} />

<div class="flex h-full flex-col bg-paper text-ink">
  <header class="bg-surface">
    <!-- The subtitle on the wordmark's baseline: the image sits on the line's
         baseline (not Tailwind's default "middle"), and the wordmark's own
         baseline is 6% of its height above the image's bottom edge. The
         pages are tabs whose underline covers the bar's bottom border. -->
    <div class="flex items-baseline gap-3 border-b border-line px-6 pt-4 pb-3">
      <h1><Wordmark class="inline h-7 w-auto align-baseline translate-y-[6%]" /></h1>
      <span class="text-sm tracking-wide text-muted">a <span class="font-display text-[1.12em] font-semibold tracking-normal text-accent">Verzeichnis</span> of <span class="font-display text-[1.12em] font-semibold tracking-normal text-brass">your</span> music</span>
      <nav class="ml-8 -mb-[calc(0.75rem+1px)] flex gap-5 self-end text-sm" aria-label="Pages">
        {#each [["search", "Search", "#", !files], ["folder", "Files", "#files", files]] as const as [name, label, href, current]}
          <a {href} aria-current={current ? "page" : undefined} class="flex items-center gap-1.5 border-b-2 px-0.5 pb-3 rounded-t-sm outline-none focus-visible:ring-1 focus-visible:ring-accent {current ? 'border-accent font-medium text-ink' : 'border-transparent text-muted hover:border-line-strong hover:text-ink'}"><Icon {name} class="size-4" />{label}</a>
        {/each}
      </nav>
      <span class="ml-auto self-center"><Settings {app} /></span>
    </div>
    {#if !files}
      <div class="space-y-3 border-b border-line px-6 py-3">
        <SearchField {app} bind:input toResults={() => tree?.focus()} />
        <Toolbar {app} />
      </div>
    {/if}
  </header>

  {#if files}
    <FilesPage {ing} />
  {:else}
    <main class="min-h-0 flex-1" onfocusin={() => (inResults = true)} onfocusout={() => (inResults = false)}>
      <ResultList {app} bind:tree toSearch={() => input?.focus()} />
    </main>
  {/if}

  <footer class="flex h-8 items-center gap-4 border-t border-line bg-surface px-6 text-xs">
    {#if files}
      {#if ing.error}<span class="text-danger">{ing.error}</span>{/if}
    {:else if app.message}
      <span class={app.message.kind === "error" ? "text-danger" : "text-owned"}>{app.message.text}</span>
    {:else}
      {#each hints as [key, what]}
        <span><kbd class="rounded border border-line bg-sunken px-1 font-mono text-[11px] text-ink">{key}</kbd> <span class="text-faint">{what}</span></span>
      {/each}
    {/if}
  </footer>
</div>
