<!-- The ingestion page (INGEST-DASH): where the files stand, by directory,
     the candidates to work on, best evidence first, and the releases of the
     collection on their way into the music database. Its view lives in the
     URL's fragment. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { duration, totalLength } from "../lib/display.ts";
  import { base, left, parts, size, TIERS, trail } from "../lib/ingest.ts";
  import { IngestState } from "../lib/ingest.svelte.ts";
  import type { Root, Tier } from "../lib/types.ts";
  import PartBar, { FILL } from "./PartBar.svelte";

  const ing = new IngestState();
  let newRoot = $state("");
  let newName = $state("");
  let rootError: string | null = $state(null);
  const dropping = (why: string) => confirm(`${why}. Remove anyway?`);

  async function addRoot(e: SubmitEvent) {
    e.preventDefault();
    const path = newRoot.trim();
    if (!path) return;
    const name = newName.trim() || base(path);
    rootError = await ing.setRoots([...ing.roots, { name, path }], dropping);
    if (!rootError) [newRoot, newName] = ["", ""];
  }

  async function removeRoot(r: Root) {
    rootError = await ing.setRoots(ing.roots.filter((x) => x.name !== r.name), dropping);
  }

  /** Point a root at the directory its files are in now; they and their decisions follow. */
  async function moveRoot(r: Root) {
    const path = prompt(`Where are the files of ${r.name} now?`, r.path)?.trim();
    if (!path || path === r.path) return;
    rootError = await ing.setRoots(ing.roots.map((x) => (x.name === r.name ? { name: r.name, path } : x)), dropping);
  }

  const rootPaths = $derived(ing.roots.map((r) => r.path));

  onMount(() => {
    ing.load(location.hash, true);
    const changed = () => ing.load(location.hash);
    addEventListener("hashchange", changed);
    return () => removeEventListener("hashchange", changed);
  });

  const total = $derived(ing.progress?.total ?? null);
  const matched = $derived(ing.releases.filter((r) => r.state === "matched"));
  const dir = $derived(ing.progress?.path ?? null);

  function toggle(t: Tier) {
    const tiers = ing.view.tiers.includes(t) ? ing.view.tiers.filter((x) => x !== t) : [...ing.view.tiers, t].sort();
    ing.go({ tiers, candidate: null });
  }

  const evidence = { mb_track: "track ID", mb_recording: "recording ID", duration: "position and length" } as const;
  const button =
    "cursor-pointer rounded-md border border-line-strong bg-surface px-3 py-1 text-sm hover:bg-sunken disabled:cursor-default disabled:opacity-50 focus-visible:ring-1 focus-visible:ring-accent outline-none";
  const link = "cursor-pointer rounded hover:underline outline-none focus-visible:ring-1 focus-visible:ring-accent";
</script>

<div class="min-h-0 flex-1 space-y-6 overflow-auto px-6 py-4">
  <!-- The music directories: where Scan looks. -->
  <section class="space-y-2 text-sm" aria-labelledby="roots">
    <h2 id="roots" class="font-semibold">Music directories</h2>
    {#if ing.roots.length === 0}
      <p class="text-muted">None yet: add the directories that hold your audio files, then scan them.</p>
    {/if}
    <ul class="flex flex-wrap gap-2">
      {#each ing.roots as r (r.name)}
        <li class="flex items-center gap-1 rounded-md border border-line bg-surface py-0.5 pr-1 pl-2 text-xs">
          <span class="font-semibold">{r.name}</span>
          <span class="font-mono text-muted">{r.path}</span>
          <button
            class="cursor-pointer rounded px-1 text-faint outline-none hover:bg-sunken hover:text-ink focus-visible:ring-1 focus-visible:ring-accent"
            title="Moved? Point {r.name} at its new directory; its files and decisions follow"
            aria-label="Move {r.name}"
            onclick={() => moveRoot(r)}
          >move</button>
          <button
            class="cursor-pointer rounded px-1 text-faint outline-none hover:bg-sunken hover:text-ink focus-visible:ring-1 focus-visible:ring-accent"
            title="Remove {r.name}; its files are forgotten"
            aria-label="Remove {r.name}"
            onclick={() => removeRoot(r)}
          >×</button>
        </li>
      {/each}
    </ul>
    <form class="flex items-center gap-2" onsubmit={addRoot}>
      <input
        bind:value={newRoot}
        placeholder="~/Music or /path/to/music"
        aria-label="Directory to add"
        class="w-80 rounded-md border border-line-strong bg-surface px-2 py-1 font-mono text-xs outline-none focus-visible:ring-1 focus-visible:ring-accent"
      />
      <input
        bind:value={newName}
        placeholder={newRoot.trim() ? base(newRoot.trim()) : "name"}
        aria-label="Name of the directory, which stays when it moves"
        class="w-32 rounded-md border border-line-strong bg-surface px-2 py-1 text-xs outline-none focus-visible:ring-1 focus-visible:ring-accent"
      />
      <button class={button} disabled={!newRoot.trim()}>Add</button>
      {#if rootError}<span class="text-danger">{rootError}</span>{/if}
    </form>
  </section>

  <!-- Scan and match -->
  <section class="flex flex-wrap items-center gap-x-6 gap-y-2 text-sm" aria-label="Scan and match">
    <span class="flex items-center gap-2">
      <button class={button} disabled={ing.scan?.running || ing.roots.length === 0} onclick={() => ing.startScan()}>Scan</button>
      <span class="text-faint">
        {#if ing.scan?.running}
          scanning: {ing.scan.done} of {ing.scan.files} files
        {:else if ing.scan?.failure}
          <span class="text-danger">{ing.scan.failure}</span>
        {:else if ing.scan && ing.scan.files > 0}
          {ing.scan.added} added, {ing.scan.changed} changed, {ing.scan.removed} removed
        {/if}
      </span>
    </span>
    <span class="flex items-center gap-2">
      <button class={button} disabled={!ing.match || ing.match.running} onclick={() => ing.startMatch()}>Match</button>
      <span class="text-faint">
        {#if !ing.match}
          no MusicBrainz database on the server
        {:else if ing.match.running}
          matching…
        {:else if ing.match.failure}
          <span class="text-danger">{ing.match.failure}</span>
        {:else if ing.match.files > 0}
          {ing.match.matched_files} of {ing.match.files} files in {ing.match.candidates} candidates
        {/if}
      </span>
    </span>
    {#if ing.progress?.outdated}
      <span class="rounded bg-sunken px-2 py-0.5 text-muted">Files have changed since the last match</span>
    {/if}
    {#if ing.error}<span class="text-danger">{ing.error}</span>{/if}
  </section>

  <!-- The releases of the collection, and the way into the music database. -->
  <section class="space-y-2 text-sm" aria-labelledby="collection">
    <h2 id="collection" class="font-semibold">Collection</h2>
    {#if ing.releases.length === 0}
      <p class="text-muted">No releases yet: open a candidate and confirm the release its files are.</p>
    {:else}
      <ul class="divide-y divide-line">
        {#each ing.releases as r (r.release_id)}
          <li class="flex items-baseline gap-2 py-1">
            <span class="min-w-0 flex-1 truncate"><span class="font-medium">{r.title}</span> <span class="text-muted">{r.artist}</span></span>
            <span class="shrink-0 text-xs text-faint">{r.files} files</span>
            {#if r.state === "approved"}
              <span class="w-20 shrink-0 text-right text-xs text-faint">approved</span>
            {:else}
              <button class="{button} w-20 shrink-0" onclick={() => ing.approve([r.release_id])}>Approve</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <div class="flex flex-wrap items-center gap-x-6 gap-y-2">
      {#if matched.length > 1}
        <button class={button} onclick={() => ing.approve(matched.map((r) => r.release_id))}>Approve all {matched.length}</button>
      {/if}
      <span class="flex items-center gap-2">
        <button class={button} disabled={!ing.fetch || ing.fetch.running} title="Take the approved releases from MusicBrainz" onclick={() => ing.startFetch()}>Fetch</button>
        <span class="text-faint">
          {#if !ing.fetch}
            no MusicBrainz mirror on the server
          {:else if ing.fetch.running}
            fetching…
          {:else if ing.fetch.failure}
            <span class="text-danger">{ing.fetch.failure}</span>
          {:else if ing.fetch.releases > 0}
            {ing.fetch.releases} releases fetched
          {/if}
        </span>
      </span>
      <span class="flex items-center gap-2">
        <button class={button} disabled={ing.projecting || ing.fetch?.running} title="Rebuild the music database from what was fetched" onclick={() => ing.project()}>Project</button>
        <span class="text-faint">
          {#if ing.projecting}
            projecting…
          {:else if ing.projected}
            {ing.projected.releases} releases: {ing.projected.albums} albums, {ing.projected.recordings} recordings{#if ing.projected.unfetched > 0}; {ing.projected.unfetched} approved releases not fetched yet{/if}
          {/if}
        </span>
      </span>
    </div>
  </section>


  {#if total}
    <!-- Where the files stand: the bar, and its numbers as a table. -->
    <section class="space-y-3" aria-labelledby="where">
      <h2 id="where" class="text-sm font-semibold">
        {#if dir}{dir}{:else}All files{/if}
      </h2>
      <PartBar counts={total} class="h-3" />
      <table class="text-sm">
        <thead class="text-left text-xs text-faint">
          <tr><th class="pr-6 font-normal"></th><th class="pr-6 text-right font-normal">files</th><th class="pr-6 text-right font-normal">length</th><th class="text-right font-normal">size</th></tr>
        </thead>
        <tbody class="font-mono text-xs">
          {#each parts(total) as p (p.key)}
            <tr class={p.amount.files === 0 ? "text-faint" : ""}>
              <td class="pr-6 font-sans text-sm">
                {#if TIERS.includes(p.key as Tier) && p.amount.files > 0}
                  <button class="{link} flex items-center gap-2" onclick={() => ing.go({ tiers: [p.key as Tier], candidate: null })}>
                    <span class="inline-block size-3 rounded-sm {FILL[p.key]}"></span>{p.label}
                  </button>
                {:else}
                  <span class="flex items-center gap-2"><span class="inline-block size-3 rounded-sm {FILL[p.key]}"></span>{p.label}</span>
                {/if}
              </td>
              <td class="pr-6 text-right">{p.amount.files}</td>
              <td class="pr-6 text-right">{totalLength(p.amount.duration_ms)}</td>
              <td class="text-right">{size(p.amount.bytes)}</td>
            </tr>
          {/each}
          <tr class="border-t border-line">
            <td class="pr-6 font-sans text-sm">All</td>
            <td class="pr-6 text-right">{total.all.files}</td>
            <td class="pr-6 text-right">{totalLength(total.all.duration_ms)}</td>
            <td class="text-right">{size(total.all.bytes)}</td>
          </tr>
        </tbody>
      </table>
    </section>

    <div class="grid gap-8 lg:grid-cols-2">
      <!-- Directories -->
      <section class="min-w-0 space-y-2" aria-labelledby="dirs">
        <h2 id="dirs" class="text-sm font-semibold">Directories</h2>
        <nav class="flex flex-wrap items-center gap-1 text-sm text-muted" aria-label="Directory">
          <button class={link} onclick={() => ing.go({ dir: null, candidate: null })}>All</button>
          {#if dir}
            {#each trail(rootPaths, dir) as d (d)}
              <span class="text-faint">/</span>
              <button class={link} onclick={() => ing.go({ dir: d, candidate: null })}>{d === trail(rootPaths, dir)[0] ? d : base(d)}</button>
            {/each}
          {/if}
        </nav>
        <ul class="divide-y divide-line text-sm">
          {#each ing.progress?.children ?? [] as c (c.path)}
            <li>
              <button
                class="grid w-full cursor-pointer grid-cols-[minmax(0,1fr)_8rem_5rem] items-center gap-3 py-1.5 text-left outline-none hover:bg-sunken focus-visible:ring-1 focus-visible:ring-accent"
                onclick={() => ing.go({ dir: c.path, candidate: null })}
              >
                <span class="truncate" title={c.path}>{dir ? base(c.path) : c.path}</span>
                <PartBar counts={c.counts} />
                <span class="text-right font-mono text-xs text-faint" title="files left to do, of all">{left(c.counts)}/{c.counts.all.files}</span>
              </button>
            </li>
          {:else}
            <li class="py-1.5 text-faint">No subdirectories</li>
          {/each}
        </ul>
      </section>

      <!-- Candidates, or one of them -->
      <section class="min-w-0 space-y-2" aria-labelledby="cands">
        {#if ing.view.candidate !== null && ing.detail}
          {@const d = ing.detail}
          <h2 id="cands" class="flex items-baseline gap-2 text-sm font-semibold">
            <button class="{link} font-normal text-muted" onclick={() => ing.go({ candidate: null })}>← Candidates</button>
            <span>{d.summary.title}</span><span class="font-normal text-muted">{d.summary.artist}</span>
          </h2>
          {#each d.editions as e, i (e.release_id)}
            <details class="rounded-md border border-line bg-surface" open={i === 0}>
              <summary class="flex cursor-pointer flex-wrap items-baseline gap-x-2 px-3 py-2 text-sm">
                <span class="inline-flex items-center gap-1 font-mono text-xs"><span class="inline-block size-2.5 rounded-sm {FILL[e.tier]}"></span>{e.tier}</span>
                <span class="font-medium">{e.title}</span>
                <span class="text-muted">{e.artist}</span>
                <span class="text-faint">{[e.date, e.country, e.format, e.catalog_number].filter(Boolean).join(" · ")}</span>
                <a class="ml-auto text-xs text-faint hover:underline" href="https://musicbrainz.org/release/{e.release_id}" target="_blank" rel="noreferrer">MusicBrainz ↗</a>
                <button
                  class={button}
                  title="These files are this release: add it to the collection, matched"
                  onclick={(ev) => {
                    ev.preventDefault();
                    ing.confirm(d.summary.id, e.release_id);
                  }}
                >This is it</button>
              </summary>
              <table class="w-full table-fixed text-xs">
                <thead class="text-left text-faint">
                  <tr><th class="w-10 px-3 font-normal">#</th><th class="font-normal">track</th><th class="w-14 font-normal">length</th><th class="w-36 font-normal">file</th><th class="w-32 font-normal">by</th></tr>
                </thead>
                <tbody>
                  {#each e.mb_tracks as t (t.mb_track_id)}
                    <tr class="border-t border-line align-top">
                      <td class="px-3 py-1 font-mono text-faint">{t.disc}.{t.position}</td>
                      <td class="truncate py-1 pr-2" title={t.title}>{t.title}</td>
                      <td class="py-1 font-mono text-faint">{duration(t.length_ms ?? null)}</td>
                      <td class="truncate py-1 pr-2 font-mono" title={t.file}>{base(t.file)}</td>
                      <td class="py-1 text-faint">
                        {evidence[t.evidence]}{#if t.conflict}<span class="text-danger" title="The file has another recording ID"> · conflict</span>{/if}
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </details>
          {/each}
        {:else}
          <h2 id="cands" class="text-sm font-semibold">Candidates</h2>
          <div class="flex items-center gap-1 text-sm" role="group" aria-label="Tiers">
            {#each TIERS as t (t)}
              <button
                class="cursor-pointer rounded-md border px-2 py-0.5 font-mono text-xs outline-none focus-visible:ring-1 focus-visible:ring-accent {ing.view.tiers.includes(t) ? 'border-primary bg-primary text-on-primary' : 'border-line-strong hover:bg-sunken'}"
                aria-pressed={ing.view.tiers.includes(t)}
                onclick={() => toggle(t)}
              >{t}</button>
            {/each}
            {#if ing.list}
              <span class="ml-2 text-faint">
                {ing.list.candidates.length} {ing.list.candidates.length === 1 ? "candidate" : "candidates"}{#if ing.list.hidden > 0}, {ing.list.hidden} hidden (files parked or gone){/if}
              </span>
            {/if}
          </div>
          <ul class="divide-y divide-line text-sm">
            {#each ing.list?.candidates ?? [] as c (c.id)}
              <li>
                <button
                  class="flex w-full cursor-pointer items-baseline gap-2 py-1.5 text-left outline-none hover:bg-sunken focus-visible:ring-1 focus-visible:ring-accent"
                  onclick={() => ing.go({ candidate: c.id })}
                >
                  <span class="inline-flex shrink-0 items-center gap-1 font-mono text-xs"><span class="inline-block size-2.5 rounded-sm {FILL[c.tier]}"></span>{c.tier}</span>
                  <span class="min-w-0 flex-1 truncate"><span class="font-medium">{c.title}</span> <span class="text-muted">{c.artist}</span></span>
                  <span class="shrink-0 text-xs text-faint">
                    {c.files} files{#if c.directories > 1} in {c.directories} dirs{/if}{#if c.editions > 1} · {c.editions} editions{/if}{#if c.conflicts > 0}<span class="text-danger"> · {c.conflicts} conflicts</span>{/if}
                  </span>
                </button>
              </li>
            {:else}
              <li class="py-1.5 text-faint">{ing.match && ing.match.files === 0 ? "Nothing matched yet" : "None"}</li>
            {/each}
          </ul>
        {/if}
      </section>
    </div>
  {/if}
</div>
