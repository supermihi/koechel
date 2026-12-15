<!-- Small line icons for entity kinds and credit roles, drawn on a 24-unit
     grid in the current text colour; shapes after Lucide (ISC). The label
     is the tooltip and what screen readers say. -->
<script lang="ts" module>
  export type IconName = "artist" | "work" | "album" | "recording" | "conductor" | "ensemble" | "soloist" | "performer" | "grip" | "chevron" | "list";
</script>

<script lang="ts">
  let { name, label, class: cls = "size-3.5" }: { name: IconName; label?: string; class?: string } = $props();
</script>

<svg
  class="inline-block shrink-0 {cls}"
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  role={label ? "img" : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : "true"}
>
  {#if label}<title>{label}</title>{/if}
  {#if name === "artist" || name === "soloist" || name === "performer"}
    <circle cx="12" cy="8" r="4" /><path d="M4 21a8 8 0 0 1 16 0" />
  {:else if name === "work"}
    <!-- An open score. -->
    <path d="M12 7v14" />
    <path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z" />
  {:else if name === "album"}
    <circle cx="12" cy="12" r="10" /><circle cx="12" cy="12" r="2.5" />
  {:else if name === "recording"}
    <path d="M9 18V5l12-2v13" /><circle cx="6" cy="18" r="3" /><circle cx="18" cy="16" r="3" />
  {:else if name === "conductor"}
    <path d="M20 4 8.5 15.5" /><path d="M8.5 15.5 4 20" stroke-width="4" />
  {:else if name === "ensemble"}
    <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" /><circle cx="9" cy="7" r="4" />
    <path d="M22 21v-2a4 4 0 0 0-3-3.87" /><path d="M16 3.13a4 4 0 0 1 0 7.75" />
  {:else if name === "list"}
    <path d="M8 6h13" /><path d="M8 12h13" /><path d="M8 18h13" /><path d="M3 6h.01" /><path d="M3 12h.01" /><path d="M3 18h.01" />
  {:else if name === "chevron"}
    <path d="m9 18 6-6-6-6" />
  {:else if name === "grip"}
    <circle cx="9" cy="6" r="1" /><circle cx="9" cy="12" r="1" /><circle cx="9" cy="18" r="1" />
    <circle cx="15" cy="6" r="1" /><circle cx="15" cy="12" r="1" /><circle cx="15" cy="18" r="1" />
  {/if}
</svg>
