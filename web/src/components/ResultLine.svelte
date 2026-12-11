<!-- One line of the result tree: a divider, a group header or a result row
     (ui.md). Rows do not repeat pills and enclosing groups. The marker opens
     a group, or shows a row's details; an album header has a separate
     tracklist action (D46). Indirect lines are dimmed, italic and have
     hollow markers. -->
<script lang="ts">
  import {
    composers,
    count,
    entityBy,
    entityName,
    names,
    performers,
    sidePerformers,
    withoutPills,
    year,
    duration,
  } from "../lib/display.ts";
  import { dividerText, groupNote, isIndirect, known, via, withinKind, type Line } from "../lib/outline.ts";
  import { AppState } from "../lib/state.svelte.ts";
  import Details from "./Details.svelte";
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
    class="group/line flex min-h-8 cursor-default items-center gap-2 rounded-md pr-2 select-none {selected
      ? focused
        ? 'bg-accent/12 ring-1 ring-accent/45'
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
      class="w-6 shrink-0 text-center text-faint hover:text-ink"
      tabindex="-1"
      aria-label={open ? "Close" : "Open"}
      onclick={toggle}>{marker}</button
    >

    <div class="flex min-w-0 flex-1 items-center gap-2">
      {#if line.item.type === "group"}
        {@const g = line.item.group}
        {@const by = entityBy(g.key, pills)}
        {@const note = groupNote(g)}
        {#if g.key.type === "album"}<KindTag kind="album" />{/if}
        <span class="truncate font-display font-semibold">{entityName(g.key)}</span>
        {#if by}<span class="truncate text-muted">{by}</span>{/if}
        {#if g.key.type === "album"}
          <span class="text-sm text-faint tabular-nums">{year(g.key.year)}</span>
          {#if g.key.owned_via}<span class="truncate text-sm text-owned">via {g.key.owned_via}</span>{/if}
        {/if}
        {#if note}<span class="shrink-0 text-sm text-owned">{note}</span>{/if}
      {:else}
        {@const row = line.item.result.row}
        {#if row.type === "performance"}
          {@const main = withoutPills(performers(row), pills)}
          {@const side = withoutPills(sidePerformers(row), pills).length}
          {@const comp = withoutPills(composers(row), pills)}
          <KindTag kind="performance" />
          <!-- Under its work, the performers say which performance it is. -->
          {#if !withinKind(line, "work") || main.length === 0}
            <span class="min-w-0 shrink truncate">
              {#if comp.length}<span>{names(comp, ", ")}:</span>{/if}
              <span class="font-semibold">{row.work}</span>
            </span>
          {/if}
          {#if main.length}
            <span class="min-w-0 flex-1 truncate text-muted" title={names(main, " / ")}>
              {names(main, " / ")}{#if side}<span class="text-faint"> +{side}</span>{/if}
            </span>
          {:else}
            <span class="flex-1"></span>
          {/if}
        {:else}
          <KindTag kind="album" />
          <span class="truncate font-semibold">{row.title}</span>
          <span class="min-w-0 flex-1 truncate text-muted">{row.artist}</span>
        {/if}
      {/if}
      {#if via(line)}<span class="shrink-0 text-sm">{via(line)}</span>{/if}
    </div>

    <div class="flex shrink-0 items-center gap-3 text-sm">
      <span class="invisible flex gap-1 group-hover/line:visible {selected ? '!visible' : ''}">
        {#if line.item.type === "group" && line.item.group.key.type === "album" && hasMembers}
          <button
            class="rounded px-1.5 text-muted not-italic hover:bg-line hover:text-ink"
            tabindex="-1"
            title="Show the whole tracklist"
            onclick={(e) => {
              e.stopPropagation();
              app.select(line.path);
              void app.toggleDetails(line);
            }}>{details ? "hide tracks" : "tracks"}</button
          >
        {/if}
        <button
          class="rounded px-1.5 text-muted hover:bg-line hover:text-ink"
          tabindex="-1"
          title="Play"
          aria-label="Play"
          onclick={(e) => {
            e.stopPropagation();
            app.play(line);
          }}>▶</button
        >
      </span>
      {#if line.item.type === "result"}
        {@const row = line.item.result.row}
        <span class="w-10 text-right text-faint tabular-nums">{year(row.year)}</span>
        {#if row.type === "performance"}
          <span class="w-16 text-right text-faint tabular-nums">{duration(row.length_ms)}</span>
          <!-- Under its only album, the badge says nothing. -->
          <span class="w-24 truncate text-owned" title={row.owned_on.join("\n")}>
            {#if !(withinKind(line, "album") && row.owned_on.length === 1)}on {count(row.owned_on.length, "album")}{/if}
          </span>
        {:else}
          <span class="w-40 truncate text-owned">{#if row.owned_via}via {row.owned_via}{/if}</span>
        {/if}
      {/if}
    </div>
  </div>
  {#if details}
    <div style:padding-left={indent}><Details expansion={details} /></div>
  {/if}
{/if}
