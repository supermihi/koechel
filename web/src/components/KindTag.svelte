<!-- The kind of an entity: artist, work, album or performance. -->
<script lang="ts">
  let { kind }: { kind: "artist" | "work" | "album" | "performance" } = $props();
  const color = {
    artist: "text-artist border-artist/40",
    work: "text-work border-work/40",
    album: "text-album border-album/40",
    performance: "text-stone-500 border-stone-300",
  };
</script>

<span class="inline-block w-11 shrink-0 rounded border px-1 text-center text-[10px] font-medium uppercase leading-4 tracking-wide {color[kind]}"
  >{kind === "performance" ? "perf" : kind}</span
>
