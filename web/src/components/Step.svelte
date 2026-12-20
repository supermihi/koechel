<!-- A tab of the files page: its name, what its steps do, their state and
     buttons. Choosing it shows its content below the tabs. The tab with the
     step to take next is outlined. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    id,
    title,
    what,
    selected,
    next,
    onselect,
    children,
  }: { id: string; title: string; what: string; selected: boolean; next: boolean; onselect: () => void; children: Snippet } = $props();
</script>

<!-- The whole card chooses the tab, the title is its keyboard control;
     the buttons inside do their own thing. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class="relative flex min-w-0 cursor-pointer flex-col gap-1.5 rounded-lg border p-3 transition-colors
    {selected ? 'bg-surface shadow-sm' : 'bg-transparent hover:bg-surface/60'}
    {next ? 'border-accent ring-1 ring-accent' : selected ? 'border-line-strong' : 'border-line'}"
  onclick={(e) => {
    if (!(e.target as HTMLElement).closest("button:not([role=tab])")) onselect();
  }}
>
  <button
    role="tab"
    id="tab-{id}"
    aria-selected={selected}
    aria-controls="panel"
    tabindex={selected ? 0 : -1}
    class="cursor-pointer self-start rounded text-left text-sm font-semibold outline-none focus-visible:ring-1 focus-visible:ring-accent"
    onclick={onselect}
  >{title}</button>
  <p class="text-xs text-muted">{what}</p>
  <div class="mt-auto flex flex-col items-start gap-1.5 pt-1 text-xs">
    {@render children()}
  </div>
  {#if selected}
    <!-- Joins the chosen tab to its content, as the header's underline does for pages. -->
    <span class="absolute inset-x-3 -bottom-[7px] h-0.5 rounded-full bg-ink"></span>
  {/if}
</div>
