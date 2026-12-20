<!-- The files of a directory as one bar, a segment per part (INGEST-DASH),
     each as wide as its files' number, length or size. Hovering a segment names it. -->
<script lang="ts" module>
  import type { PartKey } from "../lib/ingest.ts";

  /** The fill of a part; parked is hatched, not told by colour alone. */
  export const FILL: Record<PartKey, string> = {
    approved: "bg-part-approved",
    matched: "bg-part-matched",
    unique: "bg-strength-unique",
    ambiguous: "bg-strength-ambiguous",
    unproposed: "bg-unproposed",
    parked: "hatched",
    unreadable: "bg-part-unreadable",
  };
</script>

<script lang="ts">
  import { measure, parts, rough, type Measure } from "../lib/ingest.ts";
  import type { ProgressCounts } from "../lib/types.ts";

  let { counts, by, class: cls = "h-2" }: { counts: ProgressCounts; by: Measure; class?: string } = $props();
  const shown = $derived(parts(counts).filter((p) => measure(p.amount, by) > 0));
</script>

<div class="flex gap-[2px] overflow-hidden rounded {cls}" role="img" aria-label={shown.map((p) => `${p.label}: ${rough(p.amount, by)}`).join(", ")}>
  {#each shown as p (p.key)}
    <div
      class="h-full first:rounded-l last:rounded-r {FILL[p.key]}"
      style:flex-grow={measure(p.amount, by) / Math.max(measure(counts.all, by), 1)}
      title="{p.label}: {rough(p.amount, 'files')} files, {rough(p.amount, 'length')}, {rough(p.amount, 'size')}"
    ></div>
  {:else}
    <div class="h-full flex-1 rounded bg-sunken"></div>
  {/each}
</div>
