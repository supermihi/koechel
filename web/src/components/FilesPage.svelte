<!-- The files page (INGEST-DASH). A sidebar works like a file browser: the
     path of the chosen directory, where its files stand by part, the button
     that updates the files, the sync with MusicBrainz when it has changed,
     and its folders. The parts lead to the lists of
     the main area: the candidates to identify, the identified releases to
     add, the added ones. Its view lives in the URL's fragment. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { duration } from "../lib/display.ts";
  import {
    base, GROUND_LABELS, LABELS, left, MEASURES, measure, parts, rough, share, STRENGTH_HELP, STRENGTHS, trail, type Part, type PartKey,
    type Show,
  } from "../lib/ingest.ts";
  import { PAGE, type IngestState } from "../lib/ingest.svelte.ts";
  import { settings } from "../lib/settings.svelte.ts";
  import type { CandidateEdition, CollectionRelease, Strength } from "../lib/types.ts";
  import { button, link, primary } from "../lib/ui.ts";
  import Donut from "./Donut.svelte";
  import Icon from "./Icon.svelte";
  import PartBar, { FILL } from "./PartBar.svelte";

  let { ing }: { ing: IngestState } = $props();

  const rootPaths = $derived(settings.roots.map((r) => r.path));

  onMount(() => {
    ing.load(location.hash, true);
    const changed = () => ing.load(location.hash);
    addEventListener("hashchange", changed);
    return () => removeEventListener("hashchange", changed);
  });

  // The music directories changed in the settings dialog.
  let seen = settings.changes;
  $effect(() => {
    if (settings.changes === seen) return;
    seen = settings.changes;
    ing.load(location.hash);
  });

  const total = $derived(ing.progress?.total ?? null);
  const identified = $derived(ing.releases.filter((r) => r.state === "identified"));
  const added = $derived(ing.releases.filter((r) => r.state === "added"));
  const dir = $derived(ing.view.dir);
  const by = $derived(ing.view.by);
  const show = $derived(ing.view.show);
  const next = $derived(ing.next);
  const update = $derived(ing.update);
  const sync = $derived(ing.sync);
  const blocked = $derived(ing.addBlocked);
  const n = (x: number) => x.toLocaleString();
  const files = (x: number) => `${n(x)} ${x === 1 ? "file" : "files"}`;
  const releases = (x: number) => `${n(x)} ${x === 1 ? "release" : "releases"}`;

  /** A directory's name: a root's own name, else its last component. */
  const nameOf = (path: string) => settings.roots.find((r) => r.path === path)?.name ?? base(path);
  /** The directories from the root down to the chosen one. */
  const path = $derived(dir ? trail(rootPaths, dir) : []);
  /** The directory above the chosen one; null for all files. */
  const up = $derived(path.length > 1 ? path[path.length - 2]! : null);

  function toggle(t: Strength) {
    const strengths = STRENGTHS.filter((x) => (x === t) !== ing.view.strengths.includes(x));
    ing.go({ strengths, candidate: null });
  }

  /** The part under the pointer, in the donut or the legend. */
  let hovered: PartKey | null = $state(null);

  /** The legend's rows: the parts, with the candidates summed up above their strengths; `show` the list a row leads to. */
  type Row = { key: string; part: Part; keys: PartKey[]; swatch: boolean; sub: boolean; show?: Show; strength?: Strength };
  const legend: Row[] = $derived.by(() => {
    if (!total) return [];
    const ps = parts(total);
    const row = (p: Part): Row => ({
      key: p.key, part: p, keys: [p.key], swatch: true, sub: false,
      show: p.key === "added" ? "added" : p.key === "identified" ? "identified" : undefined,
    });
    const strengths = ps.filter((p) => STRENGTHS.includes(p.key as Strength));
    const sum = strengths.reduce((a, p) => ({ files: a.files + p.amount.files, duration_ms: a.duration_ms + p.amount.duration_ms, bytes: a.bytes + p.amount.bytes }), { files: 0, duration_ms: 0, bytes: 0 });
    const group: Row = { key: "candidates", part: { key: "unique", label: "Candidates", amount: sum }, keys: strengths.map((p) => p.key), swatch: false, sub: false, show: "candidates" };
    const subs = strengths.map((p): Row => ({ ...row(p), sub: true, show: "candidates", strength: p.key as Strength }));
    const rest = ps.filter((p) => !STRENGTHS.includes(p.key as Strength));
    return [...rest.slice(0, 2).map(row), group, ...subs, ...rest.slice(2).map(row)];
  });

  /** Whether a row stands for what the main area shows. */
  function chosen(r: Row): boolean {
    if (r.show !== show) return false;
    if (r.show !== "candidates") return true;
    return r.strength === undefined ? ing.view.strengths.length !== 1 : ing.view.strengths.length === 1 && ing.view.strengths[0] === r.strength;
  }

  function choose(r: Row) {
    if (r.show === "candidates") ing.go({ show: "candidates", strengths: r.strength ? [r.strength] : [], candidate: null });
    else if (r.show) ing.go({ show: r.show, candidate: null });
  }

  /** The row that the next step leads to. */
  const nextRow = $derived(next === "identify" ? "candidates" : next === "add" ? (identified.length > 0 ? "identified" : "added") : null);

  /** What tells an edition apart, each with what it is. */
  const edition = (e: CandidateEdition) =>
    [
      { label: "Release date", value: e.date },
      { label: "Country", value: e.country },
      { label: "Format", value: e.format },
      { label: "Catalogue number", value: e.catalog_number && `cat. no. ${e.catalog_number}` },
    ].filter((f): f is { label: string; value: string } => !!f.value);

  const evidence = { mb_track: "track ID", mb_recording: "recording ID", duration: "position and length" } as const;
</script>

{#snippet releaseRow(r: CollectionRelease, action: boolean)}
  <li class="flex items-baseline gap-2 py-1.5">
    <span class="min-w-0 flex-1 truncate"><span class="font-medium">{r.title ?? r.release_id}</span> <span class="text-muted">{r.artist ?? ""}</span></span>
    <span class="shrink-0 text-xs text-faint">{files(r.files)}</span>
    {#if action}
      <button class="{button} shrink-0" disabled={blocked !== null} title={blocked ?? undefined} onclick={() => ing.add([r.release_id])}>Add</button>
    {:else if r.searchable}
      <span class="shrink-0 text-xs text-muted">searchable</span>
    {:else}
      <span class="shrink-0 text-xs text-faint">{ing.adding?.running ? "adding…" : "not searchable yet"}</span>
    {/if}
  </li>
{/snippet}

{#if settings.loaded && settings.roots.length === 0}
  <!-- Nothing to start from: the way to the settings. -->
  <div class="min-h-0 flex-1 overflow-auto px-6 py-4">
    <section class="mx-auto mt-[10vh] max-w-md space-y-3 text-center text-sm">
      <h2 class="text-base font-semibold">Where is your music?</h2>
      <p class="text-muted">
        Add the directories that hold your audio files. Köchel scans them, proposes the MusicBrainz release each album is, and makes the
        releases you add searchable. It only reads your files, it never changes them.
      </p>
      <button class={primary} onclick={() => (settings.open = true)}>Add music directories…</button>
    </section>
  </div>
{:else if settings.loaded}
<!-- Below lg the sidebar is on top and everything scrolls as one. -->
<div class="flex min-h-0 flex-1 flex-col overflow-auto lg:flex-row lg:overflow-hidden">
  <aside class="space-y-5 border-line px-5 py-4 lg:w-[27rem] lg:shrink-0 lg:overflow-auto lg:border-r" aria-label="Your files">
    <!-- The path of the chosen directory, as in a file browser. -->
    <nav class="flex min-w-0 items-center gap-1 rounded-md border border-line-strong bg-surface px-1.5 py-1 text-sm" aria-label="Directory">
      <button
        class="shrink-0 cursor-pointer rounded p-1 text-muted outline-none hover:bg-sunken hover:text-ink focus-visible:ring-1 focus-visible:ring-accent disabled:cursor-default disabled:opacity-30 disabled:hover:bg-transparent"
        title="Up"
        aria-label="Up"
        disabled={dir === null}
        onclick={() => ing.go({ dir: up, candidate: null })}
      ><Icon name="chevron" class="size-3.5 rotate-180" /></button>
      <span class="flex min-w-0 flex-wrap items-center gap-x-1">
        <button class="{link} flex shrink-0 items-center gap-1 {dir === null ? 'font-medium' : 'text-muted'}" onclick={() => ing.go({ dir: null, candidate: null })}><Icon name="folder" class="size-4" />All files</button>
        {#each path as d, i (d)}
          <span class="text-faint">/</span>
          <button class="{link} truncate {i === path.length - 1 ? 'font-medium' : 'text-muted'}" title={d} onclick={() => ing.go({ dir: d, candidate: null })}>{nameOf(d)}</button>
        {/each}
      </span>
    </nav>

  {#if total}
    <!-- Where the files stand: the donut, and its numbers as a table whose rows lead to their lists. -->
    <section class="space-y-3" aria-labelledby="where">
      <div class="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
        <h2 id="where" class="text-sm font-semibold">Where they stand</h2>
        <div class="flex items-center gap-0.5 text-xs" role="radiogroup" aria-label="Measured by">
          <span class="mr-1 text-faint">by</span>
          {#each MEASURES as m (m)}
            <button
              role="radio"
              aria-checked={by === m}
              class="cursor-pointer rounded-md border px-1.5 py-px outline-none focus-visible:ring-1 focus-visible:ring-accent {by === m ? 'border-line-strong bg-surface shadow-sm' : 'border-transparent text-muted hover:bg-sunken'}"
              onclick={() => ing.go({ by: m })}
            >{m}</button>
          {/each}
        </div>
      </div>
      <div class="flex items-center gap-5">
        <Donut counts={total} {by} bind:hovered />
        <table class="min-w-0 flex-1 text-xs">
          <tbody>
            {#each legend as row (row.key)}
              {@const p = row.part}
              {@const dim = p.amount.files === 0}
              {@const on = chosen(row)}
              <tr
                class="transition-opacity {dim ? 'text-faint' : ''} {on ? 'bg-sunken font-medium' : ''} {hovered !== null && !row.keys.includes(hovered) ? 'opacity-40' : ''}"
                onmouseenter={() => { if (!dim && row.keys.length === 1) hovered = row.keys[0] ?? null; }}
                onmouseleave={() => (hovered = null)}
                title="{rough(p.amount, 'files')} files, {rough(p.amount, 'length')}, {rough(p.amount, 'size')}"
              >
                <td class="whitespace-nowrap py-px pr-2 pl-1 {row.sub ? 'pl-5' : ''}">
                  <span class="flex items-center gap-1.5">
                    {#if row.swatch}<span class="inline-block size-2.5 shrink-0 rounded-sm {FILL[p.key]}"></span>{:else}<span class="inline-block size-2.5 shrink-0"></span>{/if}
                    {#if row.show}
                      <button class="{link} text-left" title={row.strength ? STRENGTH_HELP[row.strength] : undefined} aria-current={on ? "true" : undefined} onclick={() => choose(row)}>{p.label}</button>
                    {:else}
                      {p.label}
                    {/if}
                    {#if row.key === nextRow}<span class="size-1.5 rounded-full bg-accent" title="Next step"></span>{/if}
                  </span>
                </td>
                <td class="whitespace-nowrap pr-2 text-right font-mono">{dim ? "–" : rough(p.amount, by)}</td>
                <td class="w-9 pr-1 text-right font-mono text-faint">{share(measure(p.amount, by), measure(total.all, by))}</td>
              </tr>
            {/each}
            <tr class="border-t border-line">
              <td class="pt-0.5 pr-2 pl-1"><span class="flex items-center gap-1.5"><span class="inline-block size-2.5"></span>All</span></td>
              <td class="whitespace-nowrap pt-0.5 pr-2 text-right font-mono">{rough(total.all, by)}</td>
              <td></td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  {/if}

    <!-- Updating the files: a scan, then a match, on the server. -->
    <section class="flex items-start gap-3 text-xs" aria-label="Update">
      <button
        class="{next === 'update' ? primary : button} shrink-0"
        disabled={update?.running}
        title="Find new and changed files in your music directories, then look up in MusicBrainz which releases they could be"
        onclick={() => ing.startUpdate()}
      >Update</button>
      <p class="pt-1 text-faint">
        {#if update?.phase === "scanning"}
          Scanning: {n(update.scan.done)} of {files(update.scan.files)}…
        {:else if update?.phase === "matching"}
          Looking up the files in MusicBrainz…
        {:else if update?.scan.failure}
          <span class="text-danger">{update.scan.failure}</span>
        {:else if update?.match?.failure}
          <span class="text-danger">{update.match.failure}</span>
        {:else if ing.overall?.outdated}
          Some files are new or changed since the last update.
        {:else if update && !update.can_match}
          Without a MusicBrainz database on the server, it only scans.
        {:else if update?.scan.files}
          Last update: {n(update.scan.added)} new, {n(update.scan.changed)} changed, {n(update.scan.removed)} gone{#if update.match}; {n(update.match.candidates)} candidates{/if}
        {:else}
          Your files are up to date.
        {/if}
      </p>
    </section>

    <!-- The sync with MusicBrainz, once it has changed: adding waits for it. -->
    {#if sync && (sync.behind || sync.pending || sync.running || sync.failure)}
      <section class="space-y-2 text-xs" aria-label="Sync with MusicBrainz">
        <div class="flex items-start gap-3">
          <button
            class="{sync.behind && !sync.pending ? primary : button} shrink-0"
            disabled={sync.running}
            title="Rebuild the music database from the current MusicBrainz data; it is in use at once if your collection stays the same"
            onclick={() => ing.startSync()}
          >Sync</button>
          <p class="pt-1 text-faint">
            {#if sync.running}
              Syncing with MusicBrainz…
            {:else if sync.pending}
              The sync changes your collection. Accept it to use it; until then the search uses the music database as it was.
            {:else if sync.failure}
              <span class="text-danger">{sync.failure}</span>
            {:else}
              MusicBrainz has changed since your music database was built. Adding waits for a sync.
            {/if}
          </p>
        </div>
        {#if sync.pending && !sync.running}
          {@const p = sync.pending}
          <table class="text-xs">
            <thead class="text-left text-faint">
              <tr><th class="pr-3 font-normal">table</th><th class="pr-3 text-right font-normal">added</th><th class="pr-3 text-right font-normal">removed</th><th class="text-right font-normal">changed</th></tr>
            </thead>
            <tbody class="font-mono">
              {#each p.changes as c (c.table)}
                <tr><td class="pr-3 font-sans">{c.table}</td><td class="pr-3 text-right">{n(c.added)}</td><td class="pr-3 text-right">{n(c.removed)}</td><td class="text-right">{n(c.changed)}</td></tr>
              {/each}
            </tbody>
          </table>
          <button class={primary} onclick={() => ing.acceptSync()}>Accept</button>
        {/if}
      </section>
    {/if}

    <!-- The folders of the chosen directory. -->
    <section class="space-y-1" aria-labelledby="folders">
      <h2 id="folders" class="text-sm font-semibold">Folders</h2>
      <ul class="text-sm">
        {#if up !== null || dir !== null}
          <li>
            <button
              class="flex w-full cursor-pointer items-center gap-2 rounded px-1 py-1 text-left text-muted outline-none hover:bg-sunken focus-visible:ring-1 focus-visible:ring-accent"
              onclick={() => ing.go({ dir: up, candidate: null })}
            ><Icon name="folder" class="size-4 shrink-0 text-faint" />..</button>
          </li>
        {/if}
        {#each ing.progress?.children ?? [] as c (c.path)}
          <li>
            <button
              class="grid w-full cursor-pointer grid-cols-[1rem_minmax(0,1fr)_5rem_3.5rem] items-center gap-2 rounded px-1 py-1 text-left outline-none hover:bg-sunken focus-visible:ring-1 focus-visible:ring-accent"
              title={c.path}
              onclick={() => ing.go({ dir: c.path, candidate: null })}
            >
              <Icon name="folder" class="size-4 text-faint" />
              <span class="truncate">{nameOf(c.path)}</span>
              <PartBar counts={c.counts} {by} />
              <span class="text-right font-mono text-xs text-faint" title="files left to do, of all">{left(c.counts)}/{c.counts.all.files}</span>
            </button>
          </li>
        {:else}
          <li class="px-1 py-1 text-faint">No subfolders</li>
        {/each}
      </ul>
    </section>
  </aside>

  <main class="min-w-0 flex-1 space-y-4 px-6 py-4 lg:overflow-auto">
    {#if ing.error}<p class="text-sm text-danger">{ing.error}</p>{/if}
  {#if show === "candidates"}
    {#if ing.view.candidate !== null && ing.detail}
      {@const d = ing.detail}
      <section class="space-y-2" aria-labelledby="cand">
        <button class="{link} text-xs text-muted" onclick={() => ing.go({ candidate: null })}>← Candidates</button>
        <h2 id="cand" class="text-sm font-semibold">{d.summary.title} <span class="font-normal text-muted">{d.summary.artist}</span></h2>
        <p class="flex items-center gap-1.5 text-xs text-muted">
          <span class="inline-block size-2.5 rounded-sm {FILL[d.summary.strength]}"></span>{STRENGTH_HELP[d.summary.strength]}.
        </p>
        {#each d.editions as e, i (e.release_id)}
          <details class="rounded-md border border-line bg-surface" open={i === 0}>
            <summary class="flex cursor-pointer flex-wrap items-baseline gap-x-2 px-3 py-2 text-sm">
              <span class="font-medium">{e.title}</span>
              <span class="text-muted">{e.artist}</span>
              <span class="text-faint">
                {#each edition(e) as f, j (f.label)}{#if j > 0}{" · "}{/if}<span title={f.label}>{f.value}</span>{/each}
              </span>
              <a class="ml-auto text-xs text-faint hover:underline" href="https://musicbrainz.org/release/{e.release_id}" target="_blank" rel="noreferrer">MusicBrainz ↗</a>
              <button
                class={button}
                title="These files are this release: identify them as it"
                onclick={(ev) => {
                  ev.preventDefault();
                  ing.identify(d.summary.id, e.release_id, e.title);
                }}
              >This is it</button>
              <span class="basis-full text-xs text-muted">Found by {e.grounds.map((g) => GROUND_LABELS[g]).join(", ")}</span>
            </summary>
            <table class="w-full table-fixed text-xs">
              <thead class="text-left text-faint">
                <tr><th class="w-14 px-3 font-normal">#</th><th class="font-normal">track</th><th class="w-14 font-normal">length</th><th class="w-[28%] font-normal">file</th><th class="w-32 font-normal">by</th></tr>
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
      </section>
    {:else}
      <section class="space-y-2" aria-labelledby="cands">
        {#if ing.justIdentified}
          {@const j = ing.justIdentified}
          <p class="flex flex-wrap items-baseline gap-x-2 rounded-md border border-line bg-surface px-3 py-2 text-sm" role="status">
            <span>Identified <span class="font-medium">{j.title}</span>. It becomes searchable once added.</span>
            <button class={button} disabled={blocked !== null} title={blocked ?? undefined} onclick={() => ing.add([j.release_id])}>Add it</button>
            <button class="{link} text-xs text-muted" onclick={() => ing.go({ show: "identified" })}>All identified</button>
          </p>
        {/if}
        <div>
          <h2 id="cands" class="text-sm font-semibold">Candidates</h2>
          <p class="text-xs text-muted">Releases your files could be, strongest evidence first. Open one and pick the edition you own.</p>
        </div>
        <div class="flex flex-wrap items-center gap-1 text-sm" role="group" aria-label="Strength of evidence">
          {#each STRENGTHS as t (t)}
            {@const on = ing.view.strengths.includes(t)}
            <button
              title={STRENGTH_HELP[t]}
              class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border px-2 py-0.5 text-xs outline-none focus-visible:ring-1 focus-visible:ring-accent {on ? 'border-primary bg-primary text-on-primary' : 'border-line-strong hover:bg-sunken'}"
              aria-pressed={on}
              onclick={() => toggle(t)}
            ><span class="inline-block size-2.5 rounded-sm {FILL[t]}"></span>{LABELS[t]}</button>
          {/each}
          {#if ing.list}
            <span class="ml-2 text-xs text-faint">
              {#if ing.list.candidates.length < ing.list.total}{n(ing.list.candidates.length)} of{" "}{/if}{n(ing.list.total)} {ing.list.total === 1 ? "candidate" : "candidates"}{#if dir}{" "}in {nameOf(dir)}{/if}{#if ing.list.hidden > 0}, {n(ing.list.hidden)} hidden (files parked or gone){/if}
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
                <span class="inline-block size-2.5 shrink-0 self-center rounded-sm {FILL[c.strength]}" title={LABELS[c.strength]}></span>
                <span class="min-w-0 flex-1 truncate"><span class="font-medium">{c.title}</span> <span class="text-muted">{c.artist}</span></span>
                <span class="shrink-0 text-xs text-faint">
                  {c.files} files{#if c.directories > 1} in {c.directories} folders{/if}{#if c.editions > 1} · {c.editions} editions{/if}{#if c.conflicts > 0}<span class="text-danger"> · {c.conflicts} conflicts</span>{/if}
                </span>
              </button>
            </li>
          {:else}
            <li class="py-1.5 text-faint">{ing.overall?.outdated ? "None: update the files to find some" : "None"}</li>
          {/each}
        </ul>
        {#if ing.list && ing.list.candidates.length < ing.list.total}
          <p class="flex flex-wrap items-baseline gap-x-3 text-xs text-faint">
            <button class={button} onclick={() => ing.more()}>Show {n(Math.min(PAGE, ing.list.total - ing.list.candidates.length))} more</button>
            or narrow them down by folder or strength
          </p>
        {/if}
      </section>
    {/if}
  {:else if show === "identified"}
    <section class="space-y-2" aria-labelledby="identified">
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 id="identified" class="text-sm font-semibold">Identified</h2>
          <p class="text-xs text-muted">Releases whose files you identified. Add them to the music database to find them in the search.</p>
          {#if blocked}<p class="text-xs text-danger">{blocked}</p>{/if}
        </div>
        <button class={next === "add" ? primary : button} disabled={identified.length === 0 || blocked !== null} title={blocked ?? undefined} onclick={() => ing.add(identified.map((r) => r.release_id))}>
          Add {identified.length === 1 ? "it" : identified.length === 0 ? "all" : `all ${n(identified.length)}`}
        </button>
      </div>
      {#if identified.length === 0}
        <p class="text-sm text-faint">None: open a candidate and pick the release its files are.</p>
      {:else}
        <ul class="divide-y divide-line text-sm">
          {#each identified as r (r.release_id)}{@render releaseRow(r, true)}{/each}
        </ul>
      {/if}
    </section>
  {:else}
    <section class="space-y-2" aria-labelledby="added">
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 id="added" class="text-sm font-semibold">Added</h2>
          <p class="text-xs text-muted">
            {#if !ing.adding}
              The server has no music database.
            {:else if ing.adding.phase === "reading"}
              Reading the releases from MusicBrainz…
            {:else if ing.adding.phase === "projecting"}
              Rebuilding the music database…
            {:else if ing.adding.phase === "covers"}
              Searchable now; downloading the cover images…
            {:else if ing.adding.failure}
              <span class="text-danger">{ing.adding.failure}</span>
            {:else}
              Releases in the music database, {releases(added.filter((r) => r.searchable).length)} searchable.
            {/if}
          </p>
        </div>
        {#if ing.unsearchable.length > 0 && !ing.adding?.running}
          <button class={next === "add" ? primary : button} disabled={blocked !== null} title={blocked ?? undefined} onclick={() => ing.add(ing.unsearchable.map((r) => r.release_id))}>Try again</button>
        {/if}
      </div>
      {#if added.length === 0}
        <p class="text-sm text-faint">None yet: add identified releases.</p>
      {:else}
        <ul class="divide-y divide-line text-sm">
          {#each added as r (r.release_id)}{@render releaseRow(r, false)}{/each}
        </ul>
      {/if}
    </section>
  {/if}
  </main>
</div>
{/if}
