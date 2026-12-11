<!-- The kind of an entity, as an icon in the kind's colour. Performances,
     the main results, have the logo green. -->
<script lang="ts">
  import Icon from "./Icon.svelte";

  let { kind }: { kind: "artist" | "work" | "album" | "performance" } = $props();
  const color = { artist: "text-artist", work: "text-work", album: "text-album", performance: "text-performance" };
</script>

<span class="inline-flex shrink-0 {color[kind]}"><Icon name={kind} label={kind} class="size-4" /></span>
