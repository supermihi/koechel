<!-- Small line icons for entity kinds and credit roles, drawn on a 24-unit
     grid in the current text colour; shapes after Lucide (ISC). The label
     is the tooltip and what screen readers say. A composer and a performer
     (as counted, not as a role on a row) are a person with a pen or a note, a work is a staff with the same pen. -->
<script lang="ts" module>
  export type IconName = "artist" | "composer" | "work" | "album" | "recording" | "conductor" | "ensemble" | "soloist" | "performer" | "keyboard" | "grip" | "chevron" | "sort" | "sort-asc" | "sort-desc" | "list" | "cog" | "search" | "folder" | "musicbrainz";
</script>

<script lang="ts">
  let { name, label, class: cls = "size-3.5" }: { name: IconName; label?: string; class?: string } = $props();
</script>

<svg
  class="inline-block shrink-0 {cls}"
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  role={label ? "img" : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : "true"}
>
  {#if label}<title>{label}</title>{/if}
  {#if name === "artist" || name === "soloist"}
    <circle cx="12" cy="8" r="4" /><path d="M4 21a8 8 0 0 1 16 0" />
  {:else if name === "composer" || name === "performer"}
    <!-- A smaller person, and a pen or a note in the lower right half. -->
    <circle cx="8" cy="6" r="3.5" /><path d="M1.5 20a6.5 6.5 0 0 1 10-5.5" />
    {#if name === "composer"}
      <path d="M20.2 11.8a2 2 0 0 1 2.8 2.8L16 21.6l-4 1 1-4z" />
    {:else}
      <circle cx="15" cy="20" r="2.5" /><path d="M17.5 20V10.5c2 .5 4 2 4 4.5" />
    {/if}
  {:else if name === "work"}
    <!-- A staff being written. -->
    <path d="M2 4h17" /><path d="M2 8h17" /><path d="M2 12h12" /><path d="M2 16h8" /><path d="M2 20h7" />
    <path d="M20.2 11.8a2 2 0 0 1 2.8 2.8L16 21.6l-4 1 1-4z" />
  {:else if name === "album"}
    <circle cx="12" cy="12" r="10" /><circle cx="12" cy="12" r="2.5" />
  {:else if name === "recording"}
    <path d="M9 18V5l12-2v13" /><circle cx="6" cy="18" r="3" /><circle cx="18" cy="16" r="3" />
  {:else if name === "conductor"}
    <path d="M20 4 8.5 15.5" /><path d="M8.5 15.5 4 20" stroke-width="4" />
  {:else if name === "ensemble"}
    <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" /><circle cx="9" cy="7" r="4" />
    <path d="M22 21v-2a4 4 0 0 0-3-3.87" /><path d="M16 3.13a4 4 0 0 1 0 7.75" />
  {:else if name === "keyboard"}
    <path d="M18.5 8c-1.4 0-2.6-.8-3.2-2A6.87 6.87 0 0 0 2 9v11a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-8.5C22 9.6 20.4 8 18.5 8" />
    <path d="M2 14h20" /><path d="M6 14v4" /><path d="M10 14v4" /><path d="M14 14v4" /><path d="M18 14v4" />
  {:else if name === "list"}
    <path d="M8 6h13" /><path d="M8 12h13" /><path d="M8 18h13" /><path d="M3 6h.01" /><path d="M3 12h.01" /><path d="M3 18h.01" />
  {:else if name === "cog"}
    <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" /><circle cx="12" cy="12" r="3" />
  {:else if name === "search"}
    <circle cx="11" cy="11" r="8" /><path d="m21 21-4.3-4.3" />
  {:else if name === "folder"}
    <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
  {:else if name === "musicbrainz"}
    <!-- The MusicBrainz logo's two halves in outline (assets/musicbrainz_outline.svg), scaled onto the grid. -->
    <g transform="translate(2.104 0.779) scale(0.1558)" stroke-width="8"><g transform="matrix(.99083878 0 0 .97959271 .017679 1.238465)"><g transform="matrix(.98480464 0 0 1 1.929811 0)"><path d="m70 0v144l61-35v-74z"/><path d="m57 0-61 35v74l61 35z"/></g></g></g>
  {:else if name === "chevron"}
    <path d="m9 18 6-6-6-6" />
  {:else if name === "grip"}
    <circle cx="9" cy="6" r="1" /><circle cx="9" cy="12" r="1" /><circle cx="9" cy="18" r="1" />
    <circle cx="15" cy="6" r="1" /><circle cx="15" cy="12" r="1" /><circle cx="15" cy="18" r="1" />
  {:else if name === "sort"}
    <!-- Arrows up and down: ordered by relevance. -->
    <path d="m21 16-4 4-4-4" /><path d="M17 20V4" /><path d="m3 8 4-4 4 4" /><path d="M7 4v16" />
  {:else if name === "sort-asc" || name === "sort-desc"}
    <!-- Bars from the first value to the last: short to long ascending, long to short descending. -->
    {#if name === "sort-asc"}
      <path d="m3 8 4-4 4 4" /><path d="M7 4v16" /><path d="M11 12h4" /><path d="M11 16h7" /><path d="M11 20h10" />
    {:else}
      <path d="m3 16 4 4 4-4" /><path d="M7 20V4" /><path d="M11 4h10" /><path d="M11 8h7" /><path d="M11 12h4" />
    {/if}
  {/if}
</svg>
