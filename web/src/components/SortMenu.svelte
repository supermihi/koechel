<!-- The order of one level of the result list, in a grouping pill: a button
     that shows it (arrows up and down for the default order, else the
     direction) and opens a popover to choose the field and the direction. -->
<script lang="ts">
  import { Popover } from "@ark-ui/svelte/popover";
  import { Portal } from "@ark-ui/svelte/portal";
  import type { AppState } from "../lib/state.svelte.ts";
  import { defaultSortField, sortFields, type SortField, type SortLevel } from "../lib/types.ts";
  import Icon from "./Icon.svelte";

  let { app, level, on = false }: { app: AppState; level: SortLevel; on?: boolean } = $props();

  const sort = $derived(app.sortOf(level));
  const fields = $derived(sortFields(level));
  const isDefault = $derived(sort.by === defaultSortField(level) && !sort.descending);
  const label = $derived(`By ${fields.find(([f]) => f === sort.by)?.[1]}, ${sort.descending ? "descending" : "ascending"}`);

  /** The direction a field starts in: most and longest first, else A–Z and earliest. */
  function firstDescending(by: SortField): boolean {
    return by === "count" || by === "length";
  }

  function choose(by: SortField) {
    if (by !== sort.by) app.setSort(level, by, by !== defaultSortField(level) && firstDescending(by));
  }
</script>

<Popover.Root positioning={{ placement: "bottom-end" }}>
  <Popover.Trigger
    class="-mr-1.5 cursor-pointer rounded-full p-0.5 outline-none focus-visible:ring-1 focus-visible:ring-accent {on
      ? 'hover:bg-on-primary/20'
      : 'hover:bg-sunken'} {isDefault ? 'opacity-60 hover:opacity-100' : ''}"
    title={label}
  >
    <Icon name={isDefault ? "sort" : sort.descending ? "sort-desc" : "sort-asc"} class="size-3.5" {label} />
  </Popover.Trigger>
  <Portal>
    <Popover.Positioner>
      <Popover.Content class="z-30 w-48 rounded-lg border border-line bg-surface p-2 text-sm text-ink shadow-lg outline-none">
        <div class="flex items-center gap-1 pb-1 pl-2">
          <span class="flex-1 text-xs text-faint">Order {level}s by</span>
          {#each [false, true] as descending}
            {@const chosen = sort.descending === descending}
            <button
              class="cursor-pointer rounded p-1 {chosen ? 'bg-primary text-on-primary' : 'text-muted hover:bg-sunken hover:text-ink'}"
              aria-pressed={chosen}
              onclick={() => app.setSort(level, sort.by, descending)}
            >
              <Icon name={descending ? "sort-desc" : "sort-asc"} class="size-3.5" label={descending ? "Descending" : "Ascending"} />
            </button>
          {/each}
        </div>
        <div role="radiogroup">
          {#each fields as [by, name], i (by)}
            {@const chosen = sort.by === by}
            <button
              class="flex w-full cursor-pointer items-center gap-2 rounded px-2 py-1 text-left hover:bg-sunken"
              role="radio"
              aria-checked={chosen}
              onclick={() => choose(by)}
            >
              <span class="size-1.5 shrink-0 rounded-full {chosen ? 'bg-primary' : ''}"></span>
              <span class="flex-1">{name}</span>
              {#if i === 0}<span class="text-xs text-faint">default</span>{/if}
            </button>
          {/each}
        </div>
      </Popover.Content>
    </Popover.Positioner>
  </Portal>
</Popover.Root>
