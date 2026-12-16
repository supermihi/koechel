<!-- One line of the result tree: a divider, a group header or a result row
     (ui.md). A line says only what the pills and enclosing headers do not
     (D46); a header may stand for several steps, "Abbey Road › Maxwell's
     Silver Hammer", and for several artists in one step; each step has the
     icon of its kind, the first in the icon column. A row that would say
     nothing beyond its length shows the header it is alone in instead. A
     click on a line does what Enter does: it opens or closes a group, or
     shows or hides a recording's track list. A group's marker is a chevron
     that turns down when open; a recording is a leaf without one. Only a
     recording of several tracks has details, its track list (D53): a list
     mark in the chevrons' column says so, in the accent colour while it is
     shown, and the list appears below the line, not as lines of the tree.
     Colour marks an entity's kind on its icon only; text is ink, muted or
     faint by how much it matters. Everything else is on the line: the albums it is on
     beyond those its headers name, named in full on hover and when the line
     is selected, and as many side performers as fit. Indirect lines look like
     any other: they come last, after a divider. A recording row has two lines, composer and work over
     the performers, each with an icon for their role (a keyboard for
     keyboard players), role and instruments on hover; names wrap rather
     than being cut off. The year ends the first line of every kind of line;
     only the length, a fact about the audio, has a column at the right:
     a recording's, or an album's in total. -->
<script lang="ts">
  import { names, performerIcon, performerLabel, sideNames, year, duration } from "../lib/display.ts";
  import {
    dividerText,
    headerAlbum,
    headerCount,
    lineAlbums,
    lineRecording,
    lineTracklist,
    namedAlbums,
    known,
    knownOutside,
    shown,
    via,
    withinKind,
    type Header,
    type Known,
    type Line,
  } from "../lib/outline.ts";
  import * as menu from "../lib/menu.ts";
  import { AppState } from "../lib/state.svelte.ts";
  import CountOf from "./CountOf.svelte";
  import Covers from "./Covers.svelte";
  import Details from "./Details.svelte";
  import Icon from "./Icon.svelte";
  import KindTag from "./KindTag.svelte";
  import SidePerformers from "./SidePerformers.svelte";
  import type { ArtistRef } from "../lib/types.ts";

  let { app, line, selected, focused }: { app: AppState; line: Line; selected: boolean; focused: boolean } = $props();

  const knows = $derived(known(line, app.pills));
  /** The header shown: a group's, or a row's heading. */
  const header = $derived(line.item.type === "group" ? line.item.header : line.heading);
  /** A group's marker and cover or icon are centred on all of its header,
   * a row's are on its first line. */
  const group = $derived(line.item.type === "group");
  const hasMembers = $derived(AppState.hasMembers(line));
  const recording = $derived(lineRecording(line));
  /** A group's album, whose length is in the column of lengths. */
  const groupAlbum = $derived(line.item.type === "group" ? headerAlbum(line.item.header) : null);
  const tracklist = $derived(lineTracklist(line) !== null);
  const albums = $derived(lineAlbums(line, app.pills, selected));
  const allAlbums = $derived(lineAlbums(line, app.pills, true));
  const details = $derived(app.detailsOf(line));
  const viaAlbums = $derived(line.item.type === "result" ? line.item.result.via.map(menu.album) : []);
  const ownedOn = $derived(recording ? recording.owned_on.map(menu.album) : []);
  const firstStep = $derived(header ? shown(header, line.heading ? knownOutside(line, app.pills) : knows)[0] : null);
  const firstKey = $derived(firstStep?.step.keys[0]);
  const named = $derived(namedAlbums(line, app.pills));
  const inAlbum = $derived(withinKind(line, "album"));
  /** The albums whose covers take the place of the kind's icon: a header's
   * that starts with its album, or those a row outside of any album names. */
  const slotAlbums = $derived(
    !app.coverSize ? [] : firstKey ? (firstKey.type === "album" ? [firstKey] : []) : inAlbum ? [] : named,
  );
  /** Those named below a header's album or within one: beside the text. */
  const inlineAlbums = $derived(!app.coverSize || (header && !line.heading) ? [] : inAlbum ? named : []);
  const open = $derived(hasMembers && app.isOpen(line.path));
  const indent = $derived(`${line.depth * 1.5}rem`);

  /** In zen mode, a row whose headers say all else keeps the albums it is
   * on, or failing those its length, so that it is not empty. */
  const bare = $derived.by(() => {
    if (line.item.type !== "result" || line.heading) return false;
    const c = knows.credits(line.item.result.row);
    return !c.title && c.performers.length === 0 && c.year === null;
  });

  /** The tooltip for side performers that zen mode leaves out. */
  function sideTip(side: ArtistRef[]): string {
    return app.zen && side.length && line.item.type === "result" ? `with ${sideNames(line.item.result.row, side)}` : "";
  }

  /** A click does what Enter does. */
  function click() {
    app.select(line.path);
    app.enter();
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
    aria-expanded={hasMembers ? open : undefined}
    aria-level={line.depth + 1}
    class="flex min-h-10 items-start gap-2 py-1.5 pr-3 select-none {details ? '' : 'border-b border-line'} {hasMembers ||
    tracklist
      ? 'cursor-pointer'
      : 'cursor-default'} {selected
      ? focused
        ? 'bg-accent/12 ring-1 ring-accent/45 ring-inset'
        : 'bg-sunken'
      : 'hover:bg-sunken/60'}"
    style:padding-left={indent}
    onclick={click}
  >
    <span class="flex size-6 shrink-0 items-center text-faint {hasMembers ? 'justify-center' : 'justify-end pr-0.5'} {group ? 'self-center' : ''}">
      {#if hasMembers}
        <Icon name="chevron" class="size-4 transition-transform duration-150 {open ? 'rotate-90' : ''}" />
      {:else if tracklist && recording}
        <span class={details ? "text-accent" : ""}
          ><Icon name="list" class="size-3.5" label="{recording.tracks} tracks{details ? ', shown' : ''}" /></span
        >
      {/if}
    </span>
    <!-- Outside of albums, the icon column is as wide as a stack of covers,
         so that the text of all lines starts at the same place. -->
    <span
      class="flex min-h-6 shrink-0 justify-center {group ? 'self-center' : ''} {slotAlbums.length ? 'items-start' : 'h-6 items-center'} {inAlbum &&
      !(line.heading && firstKey?.type === 'album')
        ? ''
        : app.coverSize ? '' : 'w-6'}"
      style:width={app.coverSize && !(inAlbum && !(line.heading && firstKey?.type === 'album')) ? `${app.coverSize + 8}px` : undefined}
    >
      {#if slotAlbums.length}
        <Covers albums={slotAlbums} size="large" base={app.coverSize} />
      {:else}
        <KindTag kind={firstKey?.type ?? "recording"} />
      {/if}
    </span>

    <div
      class="min-w-0 flex-1 space-y-0.5 leading-6"
      title={bare && line.item.type === "result" ? sideTip(knows.credits(line.item.result.row).side) || undefined : undefined}
    >
      {#if line.heading && line.item.type === "result"}
        {@const side = knows.credits(line.item.result.row).side}
        {@render steps(line.heading, knownOutside(line, app.pills), side)}
      {:else if line.item.type === "group"}
        {@render steps(line.item.header, knows, [])}
      {:else}
        {@const row = line.item.result.row}
        {@const c = knows.credits(row)}
        {@const second = c.performers.length > 0 || !c.title}
        {#if c.title}
          <div class="flex items-baseline gap-x-3">
            <span class="min-w-0">
              {@render workTitle(row.work, menu.title(row), c.composers, row.composer_first, second ? "" : sideTip(c.side))}
              {#if c.year !== null}<span class="ml-1 font-mono text-[13px] text-faint tabular-nums">{year(c.year)}</span>{/if}
            </span>
            {#if !second}{@render sidePerformers(c.side)}{/if}
          </div>
        {/if}
        {#if c.performers.length || (!c.title && ((c.side.length && !app.zen) || c.year !== null))}
          <div title={sideTip(c.side) || undefined} class="flex flex-wrap items-baseline gap-x-3 {withinKind(line, 'work') ? '' : 'text-sm text-muted'}">
            {#each c.performers as a (a.id)}
              {@const label = performerLabel(row, a)}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <span class="entity inline-flex items-baseline gap-1" oncontextmenu={(e) => app.openMenu(e, [menu.artist(a)])}>
                <span class="text-faint"><Icon name={performerIcon(row, a)} {label} class="size-[0.85em]" /></span
                >{a.name}
              </span>
            {/each}
            {@render sidePerformers(c.side)}
            {#if !c.title && c.year !== null}<span class="font-mono text-[13px] text-faint tabular-nums">{year(c.year)}</span>{/if}
          </div>
        {/if}
      {/if}
      {#if via(line) || (albums && (!app.zen || bare || !slotAlbums.length))}
        <div class="flex flex-wrap items-baseline gap-x-3 text-sm">
          {#if via(line)}{@render entity(via(line)!, viaAlbums)}{/if}
          {#if albums && app.zen && !bare}
            {#if !slotAlbums.length && app.coverSize}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <span class="entity inline-flex" oncontextmenu={(e) => app.openMenu(e, named.map(menu.album))}
                ><Covers albums={named} size="small" base={app.coverSize} /></span
              >
            {/if}
          {:else if albums}
            {#if inlineAlbums.length}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
              <span
                class="entity inline-flex items-center gap-1.5 text-faint"
                oncontextmenu={(e) => app.openMenu(e, inlineAlbums.map(menu.album))}
                ><Covers albums={inlineAlbums} size="small" base={app.coverSize} /><span title={allAlbums}>{albums}</span></span
              >
            {:else if slotAlbums.length}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
              <span class="entity text-faint" title={allAlbums} oncontextmenu={(e) => app.openMenu(e, ownedOn)}>{albums}</span>
            {:else}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
              <span
                class="entity inline-flex items-baseline gap-1 text-faint"
                title={allAlbums}
                oncontextmenu={(e) => app.openMenu(e, ownedOn)}
                ><span class="text-album"><Icon name="album" class="size-[0.85em]" /></span>{albums}</span
              >
            {/if}
          {/if}
        </div>
      {/if}
    </div>

    {#if app.zen && !(bare && !albums)}
      <!-- No lengths. -->
    {:else if recording}
      <span class="w-16 shrink-0 text-right font-mono text-[13px] leading-6 text-faint tabular-nums"
        >{duration(recording.length_ms)}</span
      >
    {:else if groupAlbum?.length_ms != null}
      <span class="w-16 shrink-0 text-right font-mono text-[13px] leading-6 text-faint tabular-nums"
        >{duration(groupAlbum.length_ms)}</span
      >
    {/if}
  </div>
  {#if details}
    <div class="border-b border-line pr-3 pb-2" style:padding-left={indent}><Details {app} detail={details} /></div>
  {/if}
{/if}

<!-- Text that names entities, with their menu. -->
{#snippet entity(text: string, targets: menu.Target[])}<!-- svelte-ignore a11y_no_static_element_interactions --><span
    class="entity"
    oncontextmenu={(e) => app.openMenu(e, targets)}>{text}</span
  >{/snippet}

{#snippet artists(list: ArtistRef[])}{#each list as a, i (a.id)}{#if i > 0},{" "}{/if}{@render entity(a.name, [menu.artist(a)])}{/each}{/snippet}

<!-- A work's title with its composers, or any other name of a header. -->
{#snippet workTitle(title: string, targets: menu.Target[], composers: ArtistRef[], composerFirst: boolean, tip: string)}
  {@const hidden = app.zen && !composerFirst ? composers : []}
  <span title={[names(hidden, ", "), tip].filter(Boolean).join("\n") || undefined}
    >{#if composers.length && composerFirst}{@render artists(composers)}:{" "}{/if}<span class="font-semibold"
      >{@render entity(title, [...targets, ...hidden.map(menu.artist)])}</span
    >{#if composers.length && !composerFirst && !app.zen}{" "}<span class="text-muted">– {@render artists(composers)}</span>{/if}</span
  >
{/snippet}

<!-- Side performers of the line's row, on a line it has anyway. -->
{#snippet sidePerformers(side: ArtistRef[])}
  {#if side.length && !app.zen && line.item.type === "result"}
    <SidePerformers {app} row={line.item.result.row} {side} />
  {/if}
{/snippet}

<!-- A header's steps on its first line, then its counts; a lone album's
     artist credit is its second line. `side` are the side performers of a
     row it heads. -->
{#snippet steps(h: Header, k: Known, side: ArtistRef[])}
  {@const album = headerAlbum(h)}
  {@const steps = shown(h, k)}
  {@const note = headerCount(h)}
  {@const credit = steps.length === 1 && album ? steps[0]!.by : ""}
  <div class="flex flex-wrap items-center gap-x-2" title={sideTip(side) || undefined}>
    {#each steps as s, i}
      {#if i > 0}
        {@const key = s.step.keys[0]!}
        <span class="text-faint">›</span>
        {#if key.type === "album" && app.coverSize}<Covers albums={[key]} size="small" base={app.coverSize} />{:else}<KindTag kind={key.type} />{/if}
      {/if}
      {@const key = s.step.keys[0]!}
      {#if key.type === "artist"}
        <span class="font-semibold">{@render artists(s.artists)}</span>
      {:else}
        {@render workTitle(s.name, [key.type === "work" ? menu.work(key.id, key.title) : menu.album(key)], s.composers, s.composerFirst, sideTip(side))}
      {/if}
      {#if s.by && !credit}<span class="text-muted">{@render entity(s.by, album?.artists.map(menu.artist) ?? [])}</span>{/if}
      {#if s.year !== null}<span class="font-mono text-[13px] text-faint tabular-nums">{year(s.year)}</span>{/if}
    {/each}
    {#if album?.owned_via}<span class="text-sm text-owned">via {album.owned_via}</span>{/if}
    {#if note}<span class="text-sm"><CountOf count={note} /></span>{/if}
    {@render sidePerformers(side)}
  </div>
  {#if credit}<div class="text-sm text-muted">{@render entity(credit, album!.artists.map(menu.artist))}</div>{/if}
{/snippet}
