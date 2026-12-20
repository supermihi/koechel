<!-- The files page (INGEST-DASH). A sidebar shows where the files stand,
     by part, and three tabs holding the steps into the music database, the
     next one outlined; the main area shows the chosen tab's content: the
     directories, the candidates and confirmed releases to review, the
     approved releases. Its view lives in the URL's fragment. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { duration } from "../lib/display.ts";
  import {
    base, GROUND_LABELS, LABELS, left, MEASURES, measure, parts, rough, share, STRENGTH_HELP, STRENGTHS, tabOf, trail, type Part, type PartKey,
  } from "../lib/ingest.ts";
  import { PAGE, type IngestState } from "../lib/ingest.svelte.ts";
  import { settings } from "../lib/settings.svelte.ts";
  import type { Strength } from "../lib/types.ts";
  import { button, link, primary } from "../lib/ui.ts";
  import Donut from "./Donut.svelte";
  import PartBar, { FILL } from "./PartBar.svelte";
  import Step from "./Step.svelte";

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
  const all = $derived(ing.overall?.total ?? null);
  const matched = $derived(ing.releases.filter((r) => r.state === "matched"));
  const approved = $derived(ing.releases.filter((r) => r.state === "approved"));
  const candidateFiles = $derived(all?.candidates.reduce((n, c) => n + c.amount.files, 0) ?? 0);
  const dir = $derived(ing.progress?.path ?? null);
  const next = $derived(ing.next);
  const n = (x: number) => x.toLocaleString();
  const files = (x: number) => `${n(x)} ${x === 1 ? "file" : "files"}`;
  const releases = (x: number) => `${n(x)} ${x === 1 ? "release" : "releases"}`;

  function toggle(t: Strength) {
    const strengths = STRENGTHS.filter((x) => (x === t) !== ing.view.strengths.includes(x));
    ing.go({ strengths, candidate: null });
  }

  const by = $derived(ing.view.by);

  const tab = $derived(ing.view.tab);
  const nextTab = $derived(next === null ? null : tabOf(next));
  /** The part under the pointer, in the donut or the legend. */
  let hovered: PartKey | null = $state(null);

  /** The legend's rows: the parts, with the candidates summed up above their strengths. */
  type Row = { key: string; part: Part; keys: PartKey[]; swatch: boolean; sub: boolean };
  const legend: Row[] = $derived.by(() => {
    if (!total) return [];
    const row = (p: Part, sub = false): Row => ({ key: p.key, part: p, keys: [p.key], swatch: true, sub });
    const ps = parts(total);
    const strengths = ps.filter((p) => STRENGTHS.includes(p.key as Strength));
    const sum = strengths.reduce((a, p) => ({ files: a.files + p.amount.files, duration_ms: a.duration_ms + p.amount.duration_ms, bytes: a.bytes + p.amount.bytes }), { files: 0, duration_ms: 0, bytes: 0 });
    const group: Row = { key: "candidates", part: { key: "unique", label: "Candidates", amount: sum }, keys: strengths.map((p) => p.key), swatch: false, sub: false };
    const rest = ps.filter((p) => !STRENGTHS.includes(p.key as Strength));
    return [...rest.slice(0, 2).map((p) => row(p)), group, ...strengths.map((p) => row(p, true)), ...rest.slice(2).map((p) => row(p))];
  });

  const evidence = { mb_track: "track ID", mb_recording: "recording ID", duration: "position and length" } as const;
</script>


{#if settings.loaded && settings.roots.length === 0}
  <!-- Nothing to start from: the way to the settings. -->
  <div class="min-h-0 flex-1 overflow-auto px-6 py-4">
    <section class="mx-auto mt-[10vh] max-w-md space-y-3 text-center text-sm">
      <h2 class="text-base font-semibold">Where is your music?</h2>
      <p class="text-muted">
        Add the directories that hold your audio files. Köchel scans them, proposes the MusicBrainz release each album is, and makes the
        releases you approve searchable. It only reads your files, it never changes them.
      </p>
      <button class={primary} onclick={() => (settings.open = true)}>Add music directories…</button>
    </section>
  </div>
{:else if settings.loaded}
<!-- Below lg the sidebar is on top and everything scrolls as one. -->
<div class="flex min-h-0 flex-1 flex-col overflow-auto lg:flex-row lg:overflow-hidden">
  <aside class="space-y-6 border-line px-5 py-4 lg:w-[27rem] lg:shrink-0 lg:overflow-auto lg:border-r" aria-label="Where your files stand, and the steps">
  {#if total}
    <!-- Where the files stand, on every tab: the donut, and its numbers as a table. -->
    <section class="space-y-3" aria-labelledby="where">
      <div class="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
        <h2 id="where" class="flex min-w-0 flex-wrap items-baseline gap-x-2 text-sm font-semibold">
          Where your files stand
          {#if dir}
            <span class="truncate font-mono text-xs font-normal" title={dir}>{base(dir)}</span>
            <button class="{link} text-xs font-normal text-muted" onclick={() => ing.go({ dir: null, candidate: null })}>all files</button>
          {/if}
        </h2>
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
              <tr
                class="transition-opacity {dim ? 'text-faint' : ''} {hovered !== null && !row.keys.includes(hovered) ? 'opacity-40' : ''}"
                onmouseenter={() => { if (!dim && row.keys.length === 1) hovered = row.keys[0] ?? null; }}
                onmouseleave={() => (hovered = null)}
                title="{rough(p.amount, 'files')} files, {rough(p.amount, 'length')}, {rough(p.amount, 'size')}"
              >
                <td class="whitespace-nowrap py-px pr-2 {row.sub ? 'pl-4' : ''}">
                  <span class="flex items-center gap-1.5">
                    {#if row.swatch}<span class="inline-block size-2.5 shrink-0 rounded-sm {FILL[p.key]}"></span>{:else}<span class="inline-block size-2.5 shrink-0"></span>{/if}
                    {#if row.sub && !dim}
                      <button class="{link} text-left" title={STRENGTH_HELP[p.key as Strength]} onclick={() => ing.go({ tab: "review", strengths: [p.key as Strength], candidate: null })}>{p.label}</button>
                    {:else}
                      {p.label}
                    {/if}
                  </span>
                </td>
                <td class="whitespace-nowrap pr-2 text-right font-mono">{dim ? "–" : rough(p.amount, by)}</td>
                <td class="w-9 text-right font-mono text-faint">{share(measure(p.amount, by), measure(total.all, by))}</td>
              </tr>
            {/each}
            <tr class="border-t border-line">
              <td class="pt-0.5 pr-2"><span class="flex items-center gap-1.5"><span class="inline-block size-2.5"></span>All</span></td>
              <td class="whitespace-nowrap pt-0.5 pr-2 text-right font-mono">{rough(total.all, by)}</td>
              <td></td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  {/if}

  <!-- The tabs: each holds steps and their buttons, and chooses what the main area shows. -->
  <div class="grid gap-2 text-sm" role="tablist" aria-label="Ingestion" aria-orientation="vertical">
    <Step id="files" title="Files" what="Find the audio files in your music directories, then look up in MusicBrainz which releases they could be." selected={tab === "files"} next={nextTab === "files"} onselect={() => ing.go({ tab: "files", candidate: null })}>
      <span class="text-faint">
        {#if ing.scan?.running}
          Scanning: {n(ing.scan.done)} of {files(ing.scan.files)}
        {:else if ing.scan?.failure}
          <span class="text-danger">{ing.scan.failure}</span>
        {:else if all}
          {files(all.all.files)} in {settings.roots.length} {settings.roots.length === 1 ? "directory" : "directories"}{#if all.unreadable.files > 0}, {n(all.unreadable.files)} unreadable{/if}{#if ing.scan && ing.scan.files > 0}; last scan: {n(ing.scan.added)} new, {n(ing.scan.changed)} changed, {n(ing.scan.removed)} gone{/if}
        {/if}
        <br />
        {#if !ing.match}
          Matching needs a MusicBrainz database on the server.
        {:else if ing.match.running}
          Matching…
        {:else if ing.match.failure}
          <span class="text-danger">{ing.match.failure}</span>
        {:else if ing.overall?.outdated}
          Some files are new or changed since the last match.
        {:else if all}
          {files(candidateFiles)} in candidates, {files(all.unproposed.files)} in none
        {/if}
      </span>
      <div class="flex gap-2">
        <button class={next === "scan" ? primary : button} disabled={ing.scan?.running} onclick={() => ing.startScan()}>Scan</button>
        <button class={next === "match" ? primary : button} disabled={!ing.match || ing.match.running} onclick={() => ing.startMatch()}>Match</button>
      </div>
    </Step>

    <Step id="review" title="Review" what="Confirm which release a candidate's files are, then approve the release into your collection." selected={tab === "review"} next={nextTab === "review"} onselect={() => ing.go({ tab: "review" })}>
      <span class="text-faint">
        {files(candidateFiles)} in candidates<br />{releases(matched.length)} confirmed, to approve
      </span>
      <button class={next === "review" && candidateFiles === 0 ? primary : button} disabled={matched.length === 0} onclick={() => ing.approve(matched.map((r) => r.release_id))}>
        Approve {matched.length === 1 ? "it" : matched.length === 0 ? "all" : `all ${matched.length}`}
      </button>
    </Step>

    <Step id="database" title="Music database" what="Take the approved releases from MusicBrainz, then rebuild the music database so that the search finds them." selected={tab === "database"} next={nextTab === "database"} onselect={() => ing.go({ tab: "database", candidate: null })}>
      <span class="text-faint">
        {#if !ing.fetch}
          Fetching needs a MusicBrainz mirror on the server.
        {:else if ing.fetch.running}
          Fetching…
        {:else if ing.fetch.failure}
          <span class="text-danger">{ing.fetch.failure}</span>
        {:else}
          {releases(approved.length)} approved{#if ing.fetch.releases > 0}; last fetch: {releases(ing.fetch.releases)}, {n(ing.fetch.covers_new)} new covers{/if}
        {/if}
        <br />
        {#if ing.projecting}
          Projecting…
        {:else if ing.projected}
          Searchable: {n(ing.projected.albums)} albums, {n(ing.projected.recordings)} recordings{#if ing.projected.unfetched > 0}; {releases(ing.projected.unfetched)} approved but not fetched{/if}
        {/if}
      </span>
      <div class="flex gap-2">
        <button class={next === "fetch" ? primary : button} disabled={!ing.fetch || ing.fetch.running || approved.length === 0} onclick={() => ing.startFetch()}>Fetch</button>
        <button class={next === "project" ? primary : button} disabled={ing.projecting || ing.fetch?.running} onclick={() => ing.project()}>Project</button>
      </div>
    </Step>
  </div>
  </aside>

  <div id="panel" role="tabpanel" aria-labelledby="tab-{tab}" class="min-w-0 flex-1 space-y-8 px-6 py-4 lg:overflow-auto">
  {#if tab === "files"}
      <!-- Directories -->
      <section class="min-w-0 max-w-4xl space-y-2" aria-labelledby="dirs">
        <div>
          <h2 id="dirs" class="text-sm font-semibold">Directories</h2>
          <p class="text-xs text-muted">Choose one to see only its files and candidates.</p>
        </div>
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
                class="grid w-full cursor-pointer grid-cols-[minmax(0,1fr)_14rem_5rem] items-center gap-3 py-1.5 text-left outline-none hover:bg-sunken focus-visible:ring-1 focus-visible:ring-accent"
                onclick={() => ing.go({ dir: c.path, candidate: null })}
              >
                <span class="truncate" title={c.path}>{dir ? base(c.path) : (settings.roots.find((r) => r.path === c.path)?.name ?? c.path)}</span>
                <PartBar counts={c.counts} {by} />
                <span class="text-right font-mono text-xs text-faint" title="files left to do, of all">{left(c.counts)}/{c.counts.all.files}</span>
              </button>
            </li>
          {:else}
            <li class="py-1.5 text-faint">No subdirectories</li>
          {/each}
        </ul>
      </section>
  {:else if tab === "review"}
    <!-- An open candidate takes the whole width, the confirmed releases go below it. -->
    <div class="grid gap-8 {ing.view.candidate === null ? 'xl:grid-cols-[3fr_2fr]' : ''}">
      <!-- Candidates, or one of them -->
      <section class="min-w-0 space-y-2" aria-labelledby="cands">
        {#if ing.view.candidate !== null && ing.detail}
          {@const d = ing.detail}
          <button class="{link} text-xs text-muted" onclick={() => ing.go({ candidate: null })}>← Candidates</button>
          <h2 id="cands" class="text-sm font-semibold">
            {d.summary.title} <span class="font-normal text-muted">{d.summary.artist}</span>
          </h2>
          <p class="flex items-center gap-1.5 text-xs text-muted">
            <span class="inline-block size-2.5 rounded-sm {FILL[d.summary.strength]}"></span>{STRENGTH_HELP[d.summary.strength]}.
          </p>
          {#each d.editions as e, i (e.release_id)}
            <details class="rounded-md border border-line bg-surface" open={i === 0}>
              <summary class="flex cursor-pointer flex-wrap items-baseline gap-x-2 px-3 py-2 text-sm">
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
        {:else}
          <div>
            <h2 id="cands" class="text-sm font-semibold">Candidates</h2>
            <p class="text-xs text-muted">Releases your files could be, strongest evidence first. Open one and confirm the edition you own.</p>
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
                {#if ing.list.candidates.length < ing.list.total}{n(ing.list.candidates.length)} of {/if}{n(ing.list.total)} {ing.list.total === 1 ? "candidate" : "candidates"}{#if ing.list.hidden > 0}, {n(ing.list.hidden)} hidden (files parked or gone){/if}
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
                    {c.files} files{#if c.directories > 1} in {c.directories} dirs{/if}{#if c.editions > 1} · {c.editions} editions{/if}{#if c.conflicts > 0}<span class="text-danger"> · {c.conflicts} conflicts</span>{/if}
                  </span>
                </button>
              </li>
            {:else}
              <li class="py-1.5 text-faint">{ing.overall?.outdated ? "None: match the files to find some" : "None"}</li>
            {/each}
          </ul>
          {#if ing.list && ing.list.candidates.length < ing.list.total}
            <p class="flex flex-wrap items-baseline gap-x-3 text-xs text-faint">
              <button class={button} onclick={() => ing.more()}>Show {n(Math.min(PAGE, ing.list.total - ing.list.candidates.length))} more</button>
              or narrow them down by directory or strength
            </p>
          {/if}
        {/if}
      </section>

      <!-- Confirmed releases, waiting for approval -->
      <section class="min-w-0 space-y-2 text-sm" aria-labelledby="confirmed">
        <div>
          <h2 id="confirmed" class="font-semibold">Confirmed, to approve</h2>
          <p class="text-xs text-muted">Releases whose files you confirmed. Approve one to take it into the music database with the next fetch.</p>
        </div>
        {#if matched.length === 0}
          <p class="text-faint">None: open a candidate and confirm the release its files are.</p>
        {:else}
          <ul class="divide-y divide-line">
            {#each matched as r (r.release_id)}
              <li class="flex items-baseline gap-2 py-1">
                <span class="min-w-0 flex-1 truncate"><span class="font-medium">{r.title}</span> <span class="text-muted">{r.artist}</span></span>
                <span class="shrink-0 text-xs text-faint">{r.files} files</span>
                <button class="{button} shrink-0" onclick={() => ing.approve([r.release_id])}>Approve</button>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    </div>
  {:else}
    <!-- Approved releases, the music database's source -->
    <section class="max-w-4xl space-y-2 text-sm" aria-labelledby="approved">
      <div>
        <h2 id="approved" class="font-semibold">Approved releases</h2>
        <p class="text-xs text-muted">Fetch takes them, with their works, artists and covers, from MusicBrainz; Project rebuilds the music database from what was fetched.</p>
      </div>
      {#if approved.length === 0}
        <p class="text-faint">None yet: approve confirmed releases in Review.</p>
      {:else}
        <ul class="divide-y divide-line">
          {#each approved as r (r.release_id)}
            <li class="flex items-baseline gap-2 py-1">
              <span class="min-w-0 flex-1 truncate"><span class="font-medium">{r.title}</span> <span class="text-muted">{r.artist}</span></span>
              <span class="shrink-0 text-xs text-faint">{r.files} files</span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
  </div>
</div>
{/if}
