<!-- The entity card (ui.md): everything Köchel knows of one entity, however
     the line shows it. It opens on hover, a click or right click pins it and
     shows the actions below. Names in it open their own card in its place,
     with a way back. One card for the whole app. -->
<script lang="ts">
  import { tick } from "svelte";
  import Icon from "./Icon.svelte";
  import { duration, pillKey, totalLength, year } from "../lib/display.ts";
  import { load } from "../lib/cards.ts";
  import * as menu from "../lib/menu.ts";
  import type { Target } from "../lib/menu.ts";
  import type { AppState } from "../lib/state.svelte.ts";
  import type { ArtistRef, Credit, WorkDetail } from "../lib/types.ts";

  let { app, done }: { app: AppState; done: () => void } = $props();

  const card = $derived(app.card.open);

  // A view is a list of targets to choose from, or one entity. A card starts
  // with its targets; going on to a name pushes a view, going back pops it.
  type View = { list: Target[] } | { target: Target };
  let stack = $state.raw<View[]>([]);
  let el = $state<HTMLElement>();
  let pos = $state({ left: 0, top: 0 });

  $effect(() => {
    const targets = card?.targets;
    stack = !targets ? [] : targets.length === 1 ? [{ target: targets[0]! }] : [{ list: targets }];
  });

  const view = $derived(stack.at(-1));
  const target = $derived(view && "target" in view ? view.target : null);
  const addable = $derived(!!target?.pill && !app.pills.some((p) => pillKey(p) === pillKey(target.pill!)));

  function go(t: Target) {
    stack = [...stack, { target: t }];
    app.card.pin();
  }

  function back() {
    stack = stack.slice(0, -1);
  }

  function close() {
    app.card.close();
    done();
  }

  // Below the name, or above it where there is no room, kept inside the
  // window; again whenever the view changes size.
  async function place() {
    await tick();
    if (!card || !el) return;
    const { width, height } = el.getBoundingClientRect();
    const below = card.anchor.bottom + 6;
    const top = below + height > innerHeight - 8 && card.anchor.top - height - 6 > 8 ? card.anchor.top - height - 6 : below;
    pos = {
      left: Math.max(8, Math.min(card.anchor.left, innerWidth - width - 8)),
      top: Math.max(8, Math.min(top, innerHeight - height - 8)),
    };
  }

  $effect(() => {
    void card;
    void view;
    void place();
  });

  $effect(() => {
    if (!el) return;
    const observer = new ResizeObserver(() => void place());
    observer.observe(el);
    return () => observer.disconnect();
  });

  function add() {
    if (target?.pill) app.addPill(target.pill, target.name);
    close();
  }

  const performing = (c: Credit) => c.role !== "composer" && c.role !== "lyricist";
  const roleText = (c: Credit) => (c.role === "side" ? "side" : c.role) + (c.instruments.length ? ` (${c.instruments.join(", ")})` : "");
  const plural = (n: number, noun: string) => `${n} ${noun}${n === 1 ? "" : "s"}`;
</script>

<svelte:window
  onkeydowncapture={(e) => {
    if (card && e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }}
  onpointerdowncapture={(e) => {
    if (card?.pinned && el && !el.contains(e.target as Node)) app.card.close();
  }}
  onscrollcapture={(e) => {
    if (card && !card.pinned && !el?.contains(e.target as Node)) app.card.close();
  }}
/>

{#snippet link(t: Target)}
  <button type="button" class="cursor-pointer text-left underline decoration-line-strong decoration-dotted underline-offset-2 hover:text-accent" onclick={() => go(t)}
    >{t.name}</button
  >
{/snippet}

{#snippet artistLinks(list: ArtistRef[])}
  {#each list as a, i (a.id)}{#if i > 0}, {/if}{@render link(menu.artist(a))}{/each}
{/snippet}

{#snippet field(label: string, snippet: import("svelte").Snippet)}
  <div class="flex gap-2"><span class="w-20 shrink-0 text-faint">{label}</span><span class="min-w-0">{@render snippet()}</span></div>
{/snippet}

<!-- A work's own data. -->
{#snippet work(w: WorkDetail)}
  {#if w.composers.length}{#snippet v()}{@render artistLinks(w.composers)}{/snippet}{@render field("composer", v)}{/if}
  {#if w.parents.length}
    {#snippet v()}{#each w.parents as p, i (p.id)}{#if i > 0} › {/if}{@render link(menu.work(p.id, p.title))}{/each}{/snippet}
    {@render field("part of", v)}
  {/if}
  {#if w.names.length}{#snippet v()}<span class="text-muted">{w.names.join(" · ")}</span>{/snippet}{@render field("also", v)}{/if}
  {#snippet recs()}{[plural(w.recordings, "recording"), w.length_ms !== null ? totalLength(w.length_ms) : ""].filter(Boolean).join(" · ")}{/snippet}
  {@render field("owned", recs)}
  {#if w.parts.length}
    <ul class="mt-1 max-h-40 overflow-y-auto border-t border-line pt-1">
      {#each w.parts as p (p.id)}<li class="py-px">{@render link(menu.work(p.id, p.title))}</li>{/each}
    </ul>
  {/if}
{/snippet}

{#if card}
  {@const loaded = target ? load(target.ref) : null}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div
    bind:this={el}
    role="dialog"
    tabindex="-1"
    aria-label="Details"
    class="fixed z-40 max-h-[70vh] w-96 max-w-[calc(100vw-1rem)] overflow-y-auto rounded-lg border border-line bg-surface p-3 text-sm text-ink shadow-lg"
    style:left="{pos.left}px"
    style:top="{pos.top}px"
    onpointerenter={() => app.card.hold()}
    onpointerleave={() => app.card.leave()}
    onclick={() => app.card.pin()}
  >
    {#if stack.length > 1}
      <button type="button" class="mb-1 cursor-pointer text-faint hover:text-ink" aria-label="Back" onclick={back}>← back</button>
    {/if}

    {#if view && "list" in view}
      <ul class="space-y-0.5">
        {#each view.list as t}
          <li><span class="mr-2 text-xs text-faint">{t.kind}</span>{@render link(t)}</li>
        {/each}
      </ul>
    {:else if target && loaded}
      <div class="text-xs text-faint">{target.kind}</div>
      <div class="mb-1.5 text-base font-semibold">{target.name}</div>
      {#await loaded}
        <div class="text-faint">…</div>
      {:then d}
        <div class="space-y-0.5">
          {#if d.type === "artist"}
            {@const a = d.data}
            {#snippet kind()}{a.kind}{#if a.albums}, {plural(a.albums, "album")}{/if}{/snippet}
            {@render field("is", kind)}
            {#if a.names.length}{#snippet v()}<span class="text-muted">{a.names.join(" · ")}</span>{/snippet}{@render field("also", v)}{/if}
            {#each a.roles as r}
              {@const what = r.role === "composer" || r.role === "lyricist" ? plural(r.works, "work") : plural(r.recordings, "recording")}
              {#snippet v()}{[what, r.length_ms !== null ? totalLength(r.length_ms) : ""].filter(Boolean).join(" · ")}{/snippet}
              {@render field(r.role, v)}
            {/each}
          {:else if d.type === "work"}
            {@render work(d.data)}
          {:else if d.type === "album"}
            {@const a = d.data.summary}
            {#if a.cover !== null}
              <img class="mb-1.5 size-40 rounded bg-sunken object-contain" src="/api/covers/{a.cover}?size=250" alt="" />
            {/if}
            {#snippet by()}{@render artistLinks(a.artists)}{/snippet}
            {#if a.artists.length}{@render field("by", by)}{:else if a.artist}{#snippet v()}{a.artist}{/snippet}{@render field("by", v)}{/if}
            {#snippet facts()}{[a.year !== null ? year(a.year) : "", plural(a.recordings, "recording"), a.length_ms !== null ? duration(a.length_ms) : ""].filter(Boolean).join(" · ")}{/snippet}
            {@render field("album", facts)}
            {#if a.owned_via}{#snippet v()}{a.owned_via}{/snippet}{@render field("via", v)}{/if}
          {:else if d.type === "recording"}
            {@const r = d.data.summary}
            {#each r.credits.filter(performing) as c}
              {#snippet v()}{@render link(menu.artist(c.artist))} <span class="text-faint">{roleText(c)}</span>{/snippet}
              {@render field("", v)}
            {/each}
            {#snippet facts()}{[r.year !== null ? year(r.year) : "", r.length_ms !== null ? duration(r.length_ms) : ""].filter(Boolean).join(" · ")}{/snippet}
            {#if r.year !== null || r.length_ms !== null}{@render field("recorded", facts)}{/if}
            {#if r.owned_on.length}
              {#snippet v()}{#each r.owned_on as a, i (a.id)}{#if i > 0}, {/if}{@render link(menu.album(a))}{/each}{/snippet}
              {@render field("on", v)}
            {/if}
            {#if d.data.tracks.length > 1 || r.tracks}
              <ul class="mt-1 max-h-32 overflow-y-auto border-t border-line pt-1">
                {#each d.data.tracks as t}
                  <li class="py-px">{@render link(menu.track(t))} <span class="text-xs text-faint tabular-nums">{duration(t.length_ms)}</span></li>
                {/each}
              </ul>
            {/if}
            {#if d.work}
              <div class="mt-2 border-t border-line pt-1.5">
                <div class="text-xs text-faint">work</div>
                <div class="mb-1 font-semibold">{@render link(menu.work(d.work.id, d.work.name))}</div>
                <div class="space-y-0.5">{@render work(d.work)}</div>
              </div>
            {/if}
          {:else}
            {#snippet len()}{duration(d.track.length_ms)}{/snippet}
            {@render field("length", len)}
            {#each d.track.works as w (w.id)}
              {#snippet v()}{@render link(menu.work(w.id, w.title))}{/snippet}
              {@render field("work", v)}
            {/each}
          {/if}
        </div>
      {:catch e}
        <div class="text-danger">{e.message}</div>
      {/await}

      {#if addable || target.url}
        <div class="mt-2 flex gap-1 border-t border-line pt-1.5 text-faint">
          {#if addable}
            <button
              type="button"
              class="cursor-pointer rounded-md p-1.5 hover:bg-sunken hover:text-ink"
              title={target.ref.type === "recording" ? "Add work to search" : "Add to search"}
              aria-label={target.ref.type === "recording" ? "Add work to search" : "Add to search"}
              onclick={add}><Icon name="search" class="size-4" /></button
            >
          {/if}
          {#if target.url}
            <button
              type="button"
              class="cursor-pointer rounded-md p-1.5 hover:bg-sunken hover:text-ink"
              title="Open in MusicBrainz"
              aria-label="Open in MusicBrainz"
              onclick={() => window.open(target.url!, "_blank", "noopener")}><Icon name="musicbrainz" class="size-4" /></button
            >
          {/if}
        </div>
      {/if}
    {/if}
  </div>
{/if}
