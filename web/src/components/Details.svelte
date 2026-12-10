<!-- A line's details, in place below it: a performance's recordings and the
     albums it is on, an album's tracklist. -->
<script lang="ts">
  import { duration, names, sidePerformers, trackRanges } from "../lib/display.ts";
  import type { Expansion } from "../lib/state.svelte.ts";

  let { expansion }: { expansion: Expansion } = $props();
</script>

<div class="pb-2 pl-14 text-sm">
  {#if expansion.type === "performance"}
    {@const p = expansion.detail}
    {@const side = sidePerformers(p.summary)}
    {#if side.length}
      <div class="py-0.5 text-stone-600"><span class="text-stone-400">with</span> {names(side, ", ")}</div>
    {/if}
    <ol class="max-w-2xl">
      {#each p.recordings as r}
        <li class="flex gap-4 py-0.5 pl-4">
          <span class="flex-1 truncate">{r.title}</span>
          <span class="text-stone-400 tabular-nums">{duration(r.length_ms)}</span>
        </li>
      {/each}
    </ol>
    {#each p.owned_on as c}
      <div class="py-0.5">
        <span class="text-stone-400">on</span>
        <span class="text-owned">{c.album}</span>
        <span class="text-stone-400">({trackRanges(c)})</span>
      </div>
    {/each}
  {:else}
    <ol class="max-w-2xl">
      {#each expansion.detail.tracks as t}
        <li class="flex gap-3 py-0.5">
          <span class="w-10 shrink-0 text-right text-stone-400 tabular-nums">{t.position.disc}-{t.position.position}</span>
          <span class="flex-1 truncate">{t.title}</span>
          <span class="text-stone-400 tabular-nums">{duration(t.length_ms)}</span>
        </li>
      {/each}
    </ol>
  {/if}
</div>
