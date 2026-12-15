<!-- A recording's details, in place below its line (D53): its track list.
     The line names its albums and side performers. A card sets the list
     off from the tree, so it does not read as its children. A track's
     length follows its title, small and italic, so it is not mistaken for
     the column of recording lengths. -->
<script lang="ts">
  import { duration, listedTracks } from "../lib/display.ts";
  import type { RecordingDetail } from "../lib/types.ts";

  let { detail }: { detail: RecordingDetail } = $props();
</script>

<ol class="ml-14 max-w-2xl rounded-md border border-line bg-surface px-3 py-1.5 text-sm shadow-xs">
  {#each listedTracks(detail) as r}
    <li class="py-0.5">
      {r.title}<span class="ml-2 text-xs text-faint italic tabular-nums">{duration(r.length_ms)}</span>
    </li>
  {/each}
</ol>
