<!-- One line of the result tree: a divider, a group header or a result row
     (ui.md). Rows do not repeat pills and enclosing groups. The marker opens
     a group, or shows a row's details; an album header has a separate
     tracklist action (D46). Indirect lines are dimmed, italic and have
     hollow markers. A performance row has two lines, composer and work over
     the performers, each with an icon for their role; names wrap rather
     than being cut off. -->
<script lang="ts">
  import {
    composers,
    entityBy,
    entityName,
    names,
    performerRole,
    performers,
    sidePerformers,
    withoutPills,
    year,
    duration,
  } from "../lib/display.ts";
  import { dividerText, groupCount, isIndirect, known, via, withinKind, type Line } from "../lib/outline.ts";
  import { AppState } from "../lib/state.svelte.ts";
  import CountOf from "./CountOf.svelte";
  import Details from "./Details.svelte";
  import Icon from "./Icon.svelte";
  import KindTag from "./KindTag.svelte";

  let { app, line, selected, focused }: { app: AppState; line: Line; selected: boolean; focused: boolean } = $props();

  const indirect = $derived(isIndirect(line));
  const pills = $derived(known(line, app.pills));
  const hasMembers = $derived(AppState.hasMembers(line));
  const details = $derived(app.detailsOf(line));
  const open = $derived(hasMembers ? app.isOpen(line.path) : details !== undefined);
  const marker = $derived(indirect ? (open ? "▿" : "▹") : open ? "▾" : "▸");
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
      class="w-6 shrink-0 text-center leading-6 text-faint hover:text-ink"
      tabindex="-1"
      aria-label={open ? "Close" : "Open"}
      onclick={toggle}>{marker}</button
    >
    <span class="flex h-6 shrink-0 items-center not-italic {indirect ? 'opacity-60' : ''}">
      <KindTag kind={line.item.type === "group" ? line.item.group.key.type : line.item.result.row.type} />
    </span>

    <div class="min-w-0 flex-1 space-y-0.5 leading-6">
      {#if line.item.type === "group"}
        {@const g = line.item.group}
        {@const by = entityBy(g.key, pills)}
        {@const note = groupCount(g)}
        <div class="flex flex-wrap items-center gap-x-2">
          <span class="font-semibold">{entityName(g.key)}</span>
          {#if by && g.key.type !== "album"}<span class="text-muted">{by}</span>{/if}
          {#if g.key.type === "album"}
            <span class="font-mono text-[13px] text-faint tabular-nums">{year(g.key.year)}</span>
            {#if g.key.owned_via}<span class="text-sm text-owned">via {g.key.owned_via}</span>{/if}
          {/if}
          {#if note}<span class="text-sm text-muted"><CountOf count={note} /></span>{/if}
          {#if g.key.type === "album" && hasMembers}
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
        <!-- An album's artist credit is its second line, as on an album row. -->
        {#if by && g.key.type === "album"}<div class="text-sm text-muted">{by}</div>{/if}
      {:else}
        {@const row = line.item.result.row}
        {#if row.type === "performance"}
          {@const main = withoutPills(performers(row), pills)}
          {@const side = withoutPills(sidePerformers(row), pills).length}
          {@const comp = withoutPills(composers(row), pills)}
          <!-- Under its work, the performers say which performance it is. -->
          {#if !withinKind(line, "work") || main.length === 0}
            <div>
              {#if comp.length}<span>{names(comp, ", ")}:</span>{/if}
              <span class="font-semibold">{row.work}</span>
            </div>
          {/if}
          {#if main.length || side}
            <div class="flex flex-wrap items-center gap-x-3 {withinKind(line, 'work') ? '' : 'text-sm text-muted'}">
              {#each main as a (a.id)}
                {@const role = performerRole(row, a)}
                <span class="inline-flex items-center gap-1">
                  <span class="text-faint"><Icon name={role} label={role} /></span>{a.name}
                </span>
              {/each}
              {#if side}<span class="text-faint" title="side performers">+{side}</span>{/if}
            </div>
          {/if}
        {:else}
          <div class="flex flex-wrap items-center gap-x-2">
            <span class="font-semibold">{row.title}</span>
            {#if row.owned_via}<span class="text-sm text-owned">via {row.owned_via}</span>{/if}
          </div>
          <div class="text-sm text-muted">{row.artist}</div>
        {/if}
      {/if}
      {#if via(line)}<div class="text-sm">{via(line)}</div>{/if}
    </div>

    {#if line.item.type === "result"}
      {@const row = line.item.result.row}
      <div class="flex shrink-0 gap-3 font-mono text-[13px] leading-6 text-faint tabular-nums">
        <span class="w-10 text-right">{year(row.year)}</span>
        <span class="w-16 text-right">{row.type === "performance" ? duration(row.length_ms) : ""}</span>
      </div>
    {/if}
  </div>
  {#if details}
    <div style:padding-left={indent}><Details expansion={details} /></div>
  {/if}
{/if}
