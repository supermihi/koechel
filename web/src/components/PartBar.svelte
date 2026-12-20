<!-- The files of a directory as one bar, a segment per part (INGEST-DASH),
     each as wide as its number of files. Hovering a segment names it. -->
<script lang="ts" module>
  import type { PartKey } from "../lib/ingest.ts";

  /** The fill of a part; parked is hatched, not told by colour alone. */
  export const FILL: Record<PartKey, string> = {
    approved: "bg-part-approved",
    matched: "bg-part-matched",
    A: "bg-tier-a",
    B: "bg-tier-b",
    C: "bg-tier-c",
    D: "bg-tier-d",
    unproposed: "bg-unproposed",
    parked: "hatched",
    unreadable: "bg-part-unreadable",
  };
</script>

<script lang="ts">
  import { totalLength } from "../lib/display.ts";
  import { parts, size } from "../lib/ingest.ts";
  import type { ProgressCounts } from "../lib/types.ts";

  let { counts, class: cls = "h-2" }: { counts: ProgressCounts; class?: string } = $props();
  const shown = $derived(parts(counts).filter((p) => p.amount.files > 0));
</script>

<div class="flex gap-[2px] overflow-hidden rounded {cls}" role="img" aria-label={shown.map((p) => `${p.label}: ${p.amount.files}`).join(", ")}>
  {#each shown as p (p.key)}
    <div
      class="h-full first:rounded-l last:rounded-r {FILL[p.key]}"
      style:flex-grow={p.amount.files}
      title="{p.label}: {p.amount.files} files, {totalLength(p.amount.duration_ms)}, {size(p.amount.bytes)}"
    ></div>
  {:else}
    <div class="h-full flex-1 rounded bg-sunken"></div>
  {/each}
</div>
