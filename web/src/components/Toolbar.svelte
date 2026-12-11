<!-- Above the result list: what it counts, the grouping switch and the
     direct-only toggle (ui.md). The grouping switch is one pill per key, in
     an order the user arranges by dragging; a click turns a key on or off,
     and the keys that are on group outermost first, in that order. Dragging
     a key that is off turns it on. -->
<script lang="ts">
  import { Switch } from "@ark-ui/svelte/switch";
  import { indirectCount, summary } from "../lib/outline.ts";
  import type { AppState } from "../lib/state.svelte.ts";
  import CountOf from "./CountOf.svelte";
  import { GROUP_KEYS, type GroupKey } from "../lib/types.ts";

  let { app }: { app: AppState } = $props();

  const indirect = $derived(indirectCount(app.results));

  /** The pills' order, for the session. A grouping that does not fit it
   * (from the URL) puts its keys first. */
  let arranged = $state<GroupKey[]>([...GROUP_KEYS]);
  const order = $derived.by(() => {
    const on = arranged.filter((k) => app.grouping.includes(k));
    if (on.join() === app.grouping.join()) return arranged;
    return [...app.grouping, ...arranged.filter((k) => !app.grouping.includes(k))];
  });

  function apply(keys: GroupKey[], on: GroupKey[]) {
    arranged = keys;
    app.regroup(keys.filter((k) => on.includes(k)));
  }

  function toggle(key: GroupKey) {
    const on = app.grouping.includes(key) ? app.grouping.filter((k) => k !== key) : [...app.grouping, key];
    apply(order, on);
  }

  /** The key being dragged, and the position it would be dropped at. */
  let dragged = $state<GroupKey | null>(null);
  let dropAt = $state<number | null>(null);

  function dragStart(e: DragEvent, key: GroupKey) {
    dragged = key;
    e.dataTransfer?.setData("text/plain", key);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
    if (!app.grouping.includes(key)) apply(order, [...app.grouping, key]);
  }

  /** Over the pill at `i`: before it in its left half, else after it. */
  function dragOver(e: DragEvent, i: number) {
    if (dragged === null) return;
    e.preventDefault();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    dropAt = e.clientX < r.left + r.width / 2 ? i : i + 1;
  }

  function drop(e: DragEvent) {
    e.preventDefault();
    if (dragged !== null && dropAt !== null) {
      const keys = [...order];
      const from = keys.indexOf(dragged);
      keys.splice(from, 1);
      keys.splice(from < dropAt ? dropAt - 1 : dropAt, 0, dragged);
      apply(keys, app.grouping);
    }
    dragEnd();
  }

  function dragEnd() {
    dragged = null;
    dropAt = null;
  }
</script>

<div class="flex flex-wrap items-center gap-x-6 gap-y-2 text-sm">
  <div class="flex items-center gap-2 text-muted">
    <span class="flex items-center gap-2 font-medium text-ink">
      {#each summary(app.results, app.resultsGrouping) as c, i}
        {#if i > 0}<span class="text-faint">·</span>{/if}<CountOf count={c} />
      {/each}
    </span>
    {#if !app.hideIndirect && indirect > 0}
      <span class="text-faint">· {indirect} indirect</span>
    {/if}
    {#if app.loading}<span class="size-1.5 animate-pulse rounded-full bg-brass" title="Loading"></span>{/if}
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="ml-auto flex items-center gap-1" role="group" aria-label="Group by" ondragover={(e) => dragged && e.preventDefault()} ondrop={drop}>
    <span class="mr-1 text-muted">Group by</span>
    {#each order as key, i (key)}
      {@const on = app.grouping.includes(key)}
      <span class="h-5 w-0.5 rounded {dropAt === i ? 'bg-accent' : ''}"></span>
      <button
        class="cursor-grab rounded-full border px-3 py-0.5 active:cursor-grabbing {on
          ? 'border-primary bg-primary text-on-primary'
          : 'border-line-strong bg-surface text-ink hover:bg-sunken'} {dragged === key ? 'opacity-40' : ''}"
        aria-pressed={on}
        draggable="true"
        title={on ? `Level ${app.grouping.indexOf(key) + 1}; click to stop grouping, drag to reorder` : "Click to group, drag to reorder"}
        onclick={() => toggle(key)}
        ondragstart={(e) => dragStart(e, key)}
        ondragend={dragEnd}
        ondragover={(e) => dragOver(e, i)}>{key}</button
      >
    {/each}
    <span class="h-5 w-0.5 rounded {dropAt === order.length ? 'bg-accent' : ''}"></span>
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
