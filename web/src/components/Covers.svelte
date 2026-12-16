<!-- The front covers of the albums a line names, earliest in front: one, or a
     stack of up to three. Hovering shows all of them, large and with their
     titles. An album without a cover, or whose image the server does not
     have, is a placeholder. -->
<script lang="ts" module>
  import { SvelteSet } from "svelte/reactivity";

  /** Covers whose image could not be loaded. */
  const failed = new SvelteSet<number>();
</script>

<script lang="ts">
  import Icon from "./Icon.svelte";

  type Album = { id: string; title: string; cover: number | null };
  /** `base` is the side of a large cover; a small one is half of it. */
  let { albums, size, base = 40, hover = true }: { albums: Album[]; size: "large" | "medium" | "small"; base?: number; hover?: boolean } =
    $props();

  const side = $derived({ large: base, medium: 32, small: base / 2 }[size]);
  const step = $derived(size === "small" ? 3 : 4);
  const stack = $derived(albums.slice(0, 3));

  let anchor: HTMLElement | undefined = $state();
  let popup: HTMLElement | undefined = $state();
  let shown = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function enter() {
    if (hover) timer = setTimeout(() => (shown = true), 150);
  }
  function leave() {
    clearTimeout(timer);
    shown = false;
  }
  $effect(() => () => clearTimeout(timer));

  // Beside the stack, kept inside the window. In the top layer, so that the
  // scrolling result list does not clip it.
  $effect(() => {
    if (!shown || !anchor || !popup) return;
    popup.showPopover();
    const a = anchor.getBoundingClientRect();
    const p = popup.getBoundingClientRect();
    popup.style.left = `${Math.max(8, Math.min(a.right + 8, innerWidth - p.width - 8))}px`;
    popup.style.top = `${Math.max(8, Math.min(a.top, innerHeight - p.height - 8))}px`;
  });
</script>

{#snippet image(album: Album, px: 250 | 500)}
  {#if album.cover !== null && !failed.has(album.cover)}
    {@const id = album.cover}
    <img
      class="size-full bg-sunken object-contain"
      src="/api/covers/{id}?size={px}"
      alt=""
      loading="lazy"
      draggable="false"
      onerror={() => failed.add(id)}
    />
  {:else}
    <span class="flex size-full items-center justify-center bg-sunken text-album"
      ><Icon name="album" class="size-1/2" /></span
    >
  {/if}
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<span
  bind:this={anchor}
  class="relative inline-block shrink-0 align-middle"
  style:width="{side + (stack.length - 1) * step}px"
  style:height="{side + (stack.length - 1) * step}px"
  onmouseenter={enter}
  onmouseleave={leave}
>
  {#each stack as album, i (album.id)}
    <span
      class="absolute overflow-hidden rounded-[3px] shadow-sm ring-1 ring-line-strong"
      style:width="{side}px"
      style:height="{side}px"
      style:left="{i * step}px"
      style:top="{i * step}px"
      style:z-index={stack.length - i}>{@render image(album, 250)}</span
    >
  {/each}
  {#if shown}
    <span
      bind:this={popup}
      popover="manual"
      class="pointer-events-none fixed inset-auto m-0 rounded-lg border border-line bg-surface p-3 text-ink shadow-lg"
    >
      <span class="grid gap-3" style:grid-template-columns="repeat({Math.min(albums.length, 3)}, 11rem)">
        {#each albums as album (album.id)}
          <span class="block">
            <span class="block size-44 overflow-hidden rounded ring-1 ring-line">{@render image(album, 500)}</span>
            <span class="mt-1 block text-xs leading-4 text-muted">{album.title}</span>
          </span>
        {/each}
      </span>
    </span>
  {/if}
</span>
