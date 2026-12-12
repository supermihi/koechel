<!-- One line of the result tree: a divider, a group header or a result row
     (ui.md). A line says only what the pills and enclosing headers do not
     (D48); a header may stand for several steps, "Abbey Road › Maxwell's
     Silver Hammer", and for several artists in one step; each step has the
     icon of its kind, the first in the icon column. A row that would say
     nothing beyond its length shows the header it is alone in instead. The
     marker opens
     a group, or shows a row's details; an album header has a separate
     tracklist action (D46). The marker is a chevron that turns down when
     open. Indirect lines are dimmed and italic. A performance row has two lines, composer and work over
     the performers, each with an icon for their role; names wrap rather
     than being cut off. The year ends the first line of every kind of line;
     only the length, a fact about the audio, has a column at the right. -->
<script lang="ts">
  import { names, performerRole, year, duration } from "../lib/display.ts";
  import {
    dividerText,
    headerAlbum,
    headerCount,
    isIndirect,
    known,
    knownOutside,
    shown,
    via,
    withinKind,
    type Header,
    type Known,
    type Line,
  } from "../lib/outline.ts";
  import { AppState } from "../lib/state.svelte.ts";
  import CountOf from "./CountOf.svelte";
  import Details from "./Details.svelte";
  import Icon from "./Icon.svelte";
  import KindTag from "./KindTag.svelte";

  let { app, line, selected, focused }: { app: AppState; line: Line; selected: boolean; focused: boolean } = $props();

  const indirect = $derived(isIndirect(line));
  const knows = $derived(known(line, app.pills));
  /** The header shown: a group's, or a row's heading. */
  const header = $derived(line.item.type === "group" ? line.item.header : line.heading);
  const hasMembers = $derived(AppState.hasMembers(line));
  const details = $derived(app.detailsOf(line));
  const open = $derived(hasMembers ? app.isOpen(line.path) : details !== undefined);
  const indent = $derived(`${line.depth * 1.5}rem`);

  function toggle(e: MouseEvent) {
    e.stopPropagation();
    app.select(line.path);
    if (hasMembers) app.toggleOpen(line);
    else void app.toggleDetails(line);
  }
</script>

{#if line.item.type === "divider"}
  <div class="flex items-center gap-2 pt-3 pb-1 text-xs text-faint" style:padding-left={indent}>
    <span>{dividerText(line.item.key, app.pills)}</span>
    <span class="h-px flex-1 bg-line"></span>
  </div>
{:else}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    id="line-{line.path}"
    role="treeitem"
    tabindex="-1"
    aria-selected={selected}
    aria-expanded={hasMembers || AppState.hasDetails(line) ? open : undefined}
    aria-level={line.depth + 1}
    class="group/line flex min-h-10 cursor-default items-start gap-2 border-b border-line py-1.5 pr-3 select-none {selected
      ? focused
        ? 'bg-accent/12 ring-1 ring-accent/45 ring-inset'
        : 'bg-sunken'
      : 'hover:bg-sunken/60'} {indirect ? 'text-faint italic' : ''}"
    style:padding-left={indent}
    onclick={() => app.select(line.path)}
    ondblclick={() => {
      app.select(line.path);
      app.enter();
    }}
  >
    <button
      class="flex size-6 shrink-0 items-center justify-center rounded text-faint hover:bg-line hover:text-ink"
      tabindex="-1"
      aria-label={open ? "Close" : "Open"}
      onclick={toggle}
      ><Icon name="chevron" class="size-4 transition-transform duration-150 {open ? 'rotate-90' : ''}" /></button
    >
    <span class="flex h-6 shrink-0 items-center not-italic {indirect ? 'opacity-60' : ''}">
      <KindTag
        kind={header
          ? shown(header, line.heading ? knownOutside(line, app.pills) : knows)[0]!.step.groups[0]!.key.type
          : line.item.type === "result"
            ? line.item.result.row.type
            : "album"}
      />
    </span>

    <div class="min-w-0 flex-1 space-y-0.5 leading-6">
      {#if line.heading && line.item.type === "result" && line.item.result.row.type === "performance"}
        {@const side = knows.credits(line.item.result.row).side}
        {@render steps(line.heading, knownOutside(line, app.pills), side, false)}
      {:else if line.item.type === "group"}
        {@const h = line.item.header}
        {@render steps(h, knows, 0, headerAlbum(h) !== null && hasMembers)}
      {:else}
        {@const row = line.item.result.row}
        {#if row.type === "performance"}
          {@const c = knows.credits(row)}
          {#if c.title}
            <div>
              {#if c.composers.length}<span>{names(c.composers, ", ")}:</span>{/if}
              <span class="font-semibold">{row.work}</span>
              {#if c.year !== null}<span class="ml-1 font-mono text-[13px] text-faint tabular-nums">{year(c.year)}</span>{/if}
            </div>
          {/if}
          {#if c.performers.length || c.side || (!c.title && c.year !== null)}
            <div class="flex flex-wrap items-center gap-x-3 {withinKind(line, 'work') ? '' : 'text-sm text-muted'}">
              {#each c.performers as a (a.id)}
                {@const role = performerRole(row, a)}
                <span class="inline-flex items-center gap-1">
                  <span class="text-faint"><Icon name={role} label={role} /></span>{a.name}
                </span>
              {/each}
              {#if c.side}<span class="text-faint" title="side performers">+{c.side}</span>{/if}
              {#if !c.title && c.year !== null}<span class="font-mono text-[13px] text-faint tabular-nums">{year(c.year)}</span>{/if}
            </div>
          {/if}
        {:else}
          {@const credit = knows.credit(row)}
          <div class="flex flex-wrap items-center gap-x-2">
            <span class="font-semibold">{row.title}</span>
            {#if row.year !== null}<span class="font-mono text-[13px] text-faint tabular-nums">{year(row.year)}</span>{/if}
            {#if row.owned_via}<span class="text-sm text-owned">via {row.owned_via}</span>{/if}
          </div>
          {#if credit}<div class="text-sm text-muted">{credit}</div>{/if}
        {/if}
      {/if}
      {#if via(line)}<div class="text-sm">{via(line)}</div>{/if}
    </div>

    {#if line.item.type === "result" && line.item.result.row.type === "performance"}
      <span class="w-16 shrink-0 text-right font-mono text-[13px] leading-6 text-faint tabular-nums"
        >{duration(line.item.result.row.length_ms)}</span
      >
    {/if}
  </div>
  {#if details}
    <div style:padding-left={indent}><Details expansion={details} known={knows} /></div>
  {/if}
{/if}

<!-- A header's steps on its first line, then its counts; a lone album's
     artist credit is its second line, as on an album row. `side` is the
     number of side performers of a row it heads. -->
{#snippet steps(h: Header, k: Known, side: number, tracks: boolean)}
  {@const album = headerAlbum(h)}
  {@const steps = shown(h, k)}
  {@const note = headerCount(h)}
  {@const credit = steps.length === 1 && album ? steps[0]!.by : ""}
  <div class="flex flex-wrap items-center gap-x-2">
    {#each steps as s, i}
      {#if i > 0}<span class="text-faint">›</span><KindTag kind={s.step.groups[0]!.key.type} />{/if}
      <span class="font-semibold">{s.name}</span>
      {#if s.by && !credit}<span class="text-muted">{s.by}</span>{/if}
      {#if s.year !== null}<span class="font-mono text-[13px] text-faint tabular-nums">{year(s.year)}</span>{/if}
    {/each}
    {#if album?.owned_via}<span class="text-sm text-owned">via {album.owned_via}</span>{/if}
    {#if note}<span class="text-sm"><CountOf count={note} /></span>{/if}
    {#if side}<span class="text-faint" title="side performers">+{side}</span>{/if}
    {#if tracks}
      <button
        class="rounded px-1.5 text-sm text-muted not-italic hover:bg-line hover:text-ink {details || selected
          ? ''
          : 'invisible group-hover/line:visible'}"
        tabindex="-1"
        title="Show the whole tracklist"
        onclick={(e) => {
          e.stopPropagation();
          app.select(line.path);
          void app.toggleDetails(line);
        }}>{details ? "hide tracks" : "tracks"}</button
      >
    {/if}
  </div>
  {#if credit}<div class="text-sm text-muted">{credit}</div>{/if}
{/snippet}
