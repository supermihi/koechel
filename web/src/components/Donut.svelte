<!-- Where the files of a directory stand as a donut (INGEST-DASH): a slice
     per part, as long as its files' number, length or size, the share
     approved by the same measure in the middle. Hovering a slice names it and sets `hovered`, which the legend
     beside it shares. -->
<script lang="ts" module>
  import type { PartKey } from "../lib/ingest.ts";

  /** The colour of a part's slice; parked is hatched, not told by colour alone. */
  export const STROKE: Record<PartKey, string> = {
    approved: "var(--part-approved)",
    matched: "var(--part-matched)",
    unique: "var(--strength-unique)",
    ambiguous: "var(--strength-ambiguous)",
    unproposed: "var(--unproposed)",
    parked: "url(#donut-hatch)",
    unreadable: "var(--part-unreadable)",
  };
</script>

<script lang="ts">
  import { measure, parts, rough, type Measure } from "../lib/ingest.ts";
  import type { ProgressCounts } from "../lib/types.ts";

  let { counts, by, hovered = $bindable(null) }: { counts: ProgressCounts; by: Measure; hovered?: PartKey | null } = $props();

  const R = 40;
  const C = 2 * Math.PI * R;
  /** The surface gap between slices, along the ring. */
  const GAP = 1.5;

  const slices = $derived.by(() => {
    const shown = parts(counts).filter((p) => measure(p.amount, by) > 0);
    const all = measure(counts.all, by);
    const gap = shown.length > 1 ? GAP : 0;
    let at = 0;
    return shown.map((p) => {
      const len = (measure(p.amount, by) / all) * C;
      const s = { part: p, start: at, len: Math.max(len - gap, 0.6) };
      at += len;
      return s;
    });
  });

  const approved = $derived.by(() => {
    const all = measure(counts.all, by);
    return all > 0 ? Math.floor((measure(counts.approved, by) / all) * 100) : null;
  });
</script>

<div class="relative size-32 shrink-0">
  <svg viewBox="0 0 100 100" class="size-full -rotate-90" role="img" aria-label={slices.map((s) => `${s.part.label}: ${rough(s.part.amount, by)}`).join(", ")}>
    <defs>
      <pattern id="donut-hatch" width="3" height="3" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
        <rect width="3" height="3" style:fill="var(--sunken)" />
        <line x1="0" y1="0" x2="0" y2="3" stroke-width="2.2" style:stroke="var(--line-strong)" />
      </pattern>
    </defs>
    {#if slices.length === 0}
      <circle cx="50" cy="50" r={R} fill="none" stroke-width="14" style:stroke="var(--sunken)" />
    {/if}
    {#each slices as s (s.part.key)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <circle
        cx="50"
        cy="50"
        r={R}
        fill="none"
        stroke-width={hovered === s.part.key ? 17 : 14}
        stroke-dasharray="{s.len} {C}"
        stroke-dashoffset={-s.start}
        style:stroke={STROKE[s.part.key]}
        class="transition-[stroke-width,opacity] duration-150 {hovered !== null && hovered !== s.part.key ? 'opacity-35' : ''}"
        onmouseenter={() => (hovered = s.part.key)}
        onmouseleave={() => (hovered = null)}
      >
        <title>{s.part.label}: {rough(s.part.amount, "files")} files, {rough(s.part.amount, "length")}, {rough(s.part.amount, "size")}</title>
      </circle>
    {/each}
  </svg>
  <div class="pointer-events-none absolute inset-0 flex flex-col items-center justify-center">
    <span class="font-mono text-2xl font-semibold">{approved === null ? "–" : `${approved}%`}</span>
    <span class="text-xs text-muted">approved</span>
  </div>
</div>
