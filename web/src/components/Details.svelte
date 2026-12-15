<!-- A recording's details, in place below its line (D53): its tracks and
     the albums it is on; the line names its side performers. A card sets
     them off from the tree, so they do not read as its children. A track's
     length follows its title, small and italic, so it is not mistaken for
     the column of recording lengths. The albums a recording is on have the
     album icon and colour. What the line and its headers say is not
     repeated: a single track named like the work, the enclosing album
     (D46). -->
<script lang="ts">
  import { duration, listedTracks, trackRanges } from "../lib/display.ts";
  import type { Known } from "../lib/outline.ts";
  import type { RecordingDetail } from "../lib/types.ts";
  import Icon from "./Icon.svelte";

  let { detail, known }: { detail: RecordingDetail; known: Known } = $props();
</script>

<div class="ml-14 rounded-md border border-line bg-surface px-3 py-1.5 text-sm shadow-xs">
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
