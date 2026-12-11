<!-- Above the result list: what it counts, the grouping switch and the
     direct-only toggle (ui.md). A group key click appends the key as the
     innermost level, or removes it. -->
<script lang="ts">
  import { Switch } from "@ark-ui/svelte/switch";
  import { indirectCount, summary } from "../lib/outline.ts";
  import type { AppState } from "../lib/state.svelte.ts";
  import { GROUP_KEYS } from "../lib/types.ts";

  let { app }: { app: AppState } = $props();

  const indirect = $derived(indirectCount(app.results));
</script>

<div class="flex flex-wrap items-center gap-x-6 gap-y-2 text-sm">
  <div class="flex items-center gap-2 text-muted">
    <span class="font-medium text-ink">{summary(app.results, app.resultsGrouping)}</span>
    {#if !app.hideIndirect && indirect > 0}
      <span class="text-faint">· {indirect} indirect</span>
    {/if}
    {#if app.loading}<span class="size-1.5 animate-pulse rounded-full bg-brass" title="Loading"></span>{/if}
  </div>

  <div class="ml-auto flex items-center gap-1" role="group" aria-label="Group by">
    <span class="mr-1 text-muted">Group by</span>
    {#each GROUP_KEYS as key}
      {@const place = app.grouping.indexOf(key)}
      <button
        class="flex items-center gap-1 rounded-md border px-2 py-0.5 {place >= 0
          ? 'border-primary bg-primary text-on-primary'
          : 'border-line-strong bg-surface text-ink hover:bg-sunken'}"
        aria-pressed={place >= 0}
        title={place >= 0 ? `Level ${place + 1}; click to remove` : "Add as innermost level"}
        onclick={() => app.toggleGroupKey(key)}
      >
        {#if place >= 0 && app.grouping.length > 1}<span class="text-xs text-on-primary/70">{place + 1}</span>{/if}
        {key}
      </button>
    {/each}
    <button
      class="rounded-md px-2 py-0.5 text-muted hover:bg-sunken disabled:opacity-40 disabled:hover:bg-transparent"
      disabled={app.grouping.length === 0}
      onclick={() => app.regroup([])}>none</button
    >
  </div>

  <Switch.Root
    class="flex cursor-pointer items-center gap-2"
    checked={app.hideIndirect}
    onCheckedChange={(d) => app.setHideIndirect(d.checked)}
  >
    <Switch.Control
      class="inline-flex h-5 w-9 items-center rounded-full bg-line-strong p-0.5 transition-colors data-[state=checked]:bg-primary"
    >
      <Switch.Thumb
        class="size-4 rounded-full bg-on-primary shadow transition-transform data-[state=checked]:translate-x-4"
      />
    </Switch.Control>
    <Switch.Label class="text-ink">
      Direct only{#if app.hideIndirect && app.results.hidden > 0}<span class="text-faint">
          · {app.results.hidden} hidden</span
        >{/if}
    </Switch.Label>
    <Switch.HiddenInput />
  </Switch.Root>
</div>
