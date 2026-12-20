<!-- One step of the files page's way into the music database: its number,
     name and what it does, then its state and action. The next step is
     marked. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  let { n, title, what, next, children }: { n: number; title: string; what: string; next: boolean; children: Snippet } = $props();
</script>

<li
  class="flex min-w-0 flex-col gap-1.5 rounded-lg border bg-surface p-3 {next ? 'border-accent ring-1 ring-accent' : 'border-line'}"
  aria-current={next ? "step" : undefined}
>
  <div class="flex items-center gap-2">
    <span class="flex size-5 shrink-0 items-center justify-center rounded-full font-mono text-xs {next ? 'bg-accent text-paper' : 'bg-sunken text-muted'}">{n}</span>
    <h3 class="font-semibold">{title}</h3>
    {#if next}<span class="ml-auto text-xs font-medium text-accent">next</span>{/if}
  </div>
  <p class="text-xs text-muted">{what}</p>
  <div class="mt-auto flex flex-col items-start gap-1.5 pt-1 text-xs">
    {@render children()}
  </div>
</li>
