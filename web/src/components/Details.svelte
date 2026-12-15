<!-- A recording's details, in place below its line (D53): its side
     performers, its tracks and the albums it is on. A rule at the left sets
     them off from the tree, so they do not read as its children. A track's
     length follows its title, small and italic, so it is not mistaken for
     the column of recording lengths. The albums a recording is on have the
     album icon and colour. What the line and its headers say is not
     repeated: a single track named like the work, the enclosing album
     (D46). -->
<script lang="ts">
  import { duration, listedTracks, names, sidePerformers, trackRanges } from "../lib/display.ts";
  import type { Known } from "../lib/outline.ts";
  import type { RecordingDetail } from "../lib/types.ts";
  import Icon from "./Icon.svelte";

  let { detail, known }: { detail: RecordingDetail; known: Known } = $props();
  const side = $derived(sidePerformers(detail.summary));
</script>

<div class="mb-2 ml-14 border-l-2 border-line pl-3 text-sm">
  {#if side.length}
    <div class="py-0.5 text-muted"><span class="text-faint">with</span> {names(side, ", ")}</div>
  {/if}
  <ol class="max-w-2xl">
    {#each listedTracks(detail) as r}
      <li class="py-0.5 pl-4">
        {r.title}<span class="ml-2 text-xs text-faint italic tabular-nums">{duration(r.length_ms)}</span>
      </li>
    {/each}
  </ol>
  {#each detail.owned_on as c}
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
</div>
