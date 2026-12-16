<!-- A recording's details, in place below its line (D53): its track list,
     as a bullet list in smaller type, so that it does not read as lines of
     the tree. The line names its albums and side performers. A track's
     length follows its title, small and italic, so it is not mistaken for
     the column of recording lengths. -->
<script lang="ts">
  import { duration } from "../lib/display.ts";
  import { track } from "../lib/menu.ts";
  import type { AppState } from "../lib/state.svelte.ts";
  import type { RecordingDetail } from "../lib/types.ts";

  let { app, detail }: { app: AppState; detail: RecordingDetail } = $props();
</script>

<ul class="ml-14 max-w-2xl list-disc pt-0.5 pl-5 text-sm marker:text-faint">
  {#each detail.tracks as r}
    <li class="py-0.5">
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <span class="entity" oncontextmenu={(e) => app.openMenu(e, track(r))}>{r.title}</span>{#if !app.zen}<span class="ml-2 text-xs text-faint italic tabular-nums">{duration(r.length_ms)}</span>{/if}
    </li>
  {/each}
</ul>
