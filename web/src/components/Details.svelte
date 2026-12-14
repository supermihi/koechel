<!-- A line's details, in place below it: a performance's recordings and the
     albums it is on, an album's tracklist. A track's length follows its
     title, small and italic, so it is not mistaken for the column of
     performance lengths. The albums a performance is on have the album
     icon and colour. What the line and its headers say is not repeated: a
     single recording named like the work, the enclosing album (D46). -->
<script lang="ts">
  import { duration, listedRecordings, names, sidePerformers, trackRanges } from "../lib/display.ts";
  import type { Known } from "../lib/outline.ts";
  import type { Expansion } from "../lib/state.svelte.ts";
  import Icon from "./Icon.svelte";

  let { expansion, known }: { expansion: Expansion; known: Known } = $props();
</script>

<div class="pb-2 pl-14 text-sm">
  {#if expansion.type === "performance"}
    {@const p = expansion.detail}
    {@const side = sidePerformers(p.summary)}
    {#if side.length}
      <div class="py-0.5 text-muted"><span class="text-faint">with</span> {names(side, ", ")}</div>
    {/if}
    <ol class="max-w-2xl">
      {#each listedRecordings(p) as r}
        <li class="py-0.5 pl-4">
          {r.title}<span class="ml-2 text-xs text-faint italic tabular-nums">{duration(r.length_ms)}</span>
        </li>
      {/each}
    </ol>
    {#each p.owned_on as c}
      <div class="flex items-center gap-1.5 py-0.5">
        {#if known.album(c.album.id)}
          <span class="text-faint">track {trackRanges(c)}</span>
        {:else}
          <span class="inline-flex text-album"><Icon name="album" label="on album" /></span>
          <span class="text-album">{c.album.title}</span>
          <span class="text-faint">({trackRanges(c)})</span>
        {/if}
      </div>
    {/each}
  {:else}
    <ol class="max-w-2xl">
      {#each expansion.detail.tracks as t}
        <li class="flex gap-3 py-0.5">
          <span class="w-10 shrink-0 text-right font-mono text-[13px] text-faint tabular-nums">{t.position.disc}-{t.position.position}</span>
          <span class="flex-1">
            {t.title}<span class="ml-2 text-xs text-faint italic tabular-nums">{duration(t.length_ms)}</span>
          </span>
        </li>
      {/each}
    </ol>
  {/if}
</div>
