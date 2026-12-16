<!-- Side performers of a row, at the end of a line it has anyway: it takes
     the width left there and names as many as fit and the number of the others, with
     all of them on hover (D46). Its width does not depend on its content. -->
<script lang="ts">
  import { sideNames, sideText } from "../lib/display.ts";
  import { artist } from "../lib/menu.ts";
  import type { AppState } from "../lib/state.svelte.ts";
  import type { ArtistRef, RecordingRow } from "../lib/types.ts";

  let { app, row, side }: { app: AppState; row: RecordingRow; side: ArtistRef[] } = $props();

  let el = $state<HTMLElement>();
  let width = $state(0);
  // Measurements are off until the fonts are there.
  let fonts = $state(0);
  void document.fonts.ready.then(() => fonts++);

  const context = document.createElement("canvas").getContext("2d");
  const text = $derived.by(() => {
    void fonts;
    if (!el || !context) return sideText(row, side, () => false);
    context.font = getComputedStyle(el).font;
    return sideText(row, side, (s) => Math.ceil(context.measureText(s).width) <= width);
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<span
  oncontextmenu={(e) => app.openMenu(e, side.map(artist))}
  bind:this={el}
  bind:clientWidth={width}
  class="min-w-0 flex-1 basis-8 truncate text-sm text-faint"
  title="with {sideNames(row, side)}">{text}</span
>
