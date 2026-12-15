<!-- A recording's details, in place below its line (D53): its track list,
     as a bullet list in smaller type, so that it does not read as lines of
     the tree. The line names its albums and side performers. A track's
     length follows its title, small and italic, so it is not mistaken for
     the column of recording lengths. -->
<script lang="ts">
  import { duration } from "../lib/display.ts";
  import type { RecordingDetail } from "../lib/types.ts";

  let { detail }: { detail: RecordingDetail } = $props();
</script>

<ul class="ml-14 max-w-2xl list-disc pt-0.5 pl-5 text-sm marker:text-faint">
  {#each detail.tracks as r}
    <li class="py-0.5">
      {r.title}<span class="ml-2 text-xs text-faint italic tabular-nums">{duration(r.length_ms)}</span>
    </li>
  {/each}
</ul>
