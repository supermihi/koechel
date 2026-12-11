<!-- A count as number and icon, "12 ♫" for 12 performances, in the colour of
     what it counts; the words are the tooltip and what screen readers say. The icon is sized
     to the font and sits on the baseline, like the digits. -->
<script lang="ts">
  import { countText, type Count, type Counted } from "../lib/outline.ts";
  import Icon, { type IconName } from "./Icon.svelte";

  let { count }: { count: Count } = $props();

  const icon: Record<Counted, [IconName, string]> = {
    composer: ["artist", "text-artist"],
    performer: ["artist", "text-artist"],
    work: ["work", "text-work"],
    album: ["album", "text-album"],
    "ungrouped album": ["album", "text-album"],
    performance: ["performance", "text-performance"],
  };
  const [name, color] = $derived(icon[count.what]);
</script>

<span class="inline-flex items-baseline gap-1 tabular-nums {color}" title={countText(count)}>
  <span class="sr-only">{countText(count)}</span>
  <span aria-hidden="true">{count.n}{#if count.of !== undefined}<span class="text-faint">/{count.of}</span>{/if}</span>
  <Icon {name} class="size-[0.85em]" />
</span>
