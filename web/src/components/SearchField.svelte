<!-- The search field: pills, then the free text; the suggestion list pops up
     below after a typing pause (ui.md). ↑/↓ choose, Enter picks, Esc closes;
     Backspace in an empty field drops the last pill; Tab, ↓ or Enter without
     suggestions go to the results. -->
<script lang="ts">
  import { entityBy, entityName } from "../lib/display.ts";
  import * as menu from "../lib/menu.ts";
  import type { AppState } from "../lib/state.svelte.ts";
  import Covers from "./Covers.svelte";
  import KindTag from "./KindTag.svelte";

  let { app, input = $bindable(), toResults }: { app: AppState; input?: HTMLInputElement; toResults: () => void } =
    $props();

  let list: HTMLUListElement | undefined = $state();

  function onkeydown(e: KeyboardEvent) {
    const open = app.suggestions.length > 0;
    if (e.key === "ArrowDown" && open) app.moveSuggestion(1);
    else if (e.key === "ArrowUp" && open) app.moveSuggestion(-1);
    else if (e.key === "Enter" && open) app.pick();
    else if (e.key === "Escape" && open) app.closeSuggestions();
    else if (e.key === "Backspace" && app.text === "" && app.pills.length > 0) app.removePill(app.pills.length - 1);
    else if ((e.key === "Tab" && !e.shiftKey) || e.key === "ArrowDown" || e.key === "Enter") {
      app.closeSuggestions();
      toResults();
    } else return;
    e.preventDefault();
  }

  $effect(() => {
    list?.children[app.suggestionIndex]?.scrollIntoView({ block: "nearest" });
  });
</script>

<div class="relative">
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    class="flex min-h-11 flex-wrap items-center gap-1.5 rounded-lg border border-line-strong bg-surface px-2 py-1.5 shadow-sm focus-within:border-accent focus-within:ring-2 focus-within:ring-accent/25"
    onclick={() => input?.focus()}
  >
    {#each app.pills as pill, i (`${pill.kind}:${pill.id}`)}
      <span
        role="group"
        class="flex items-center gap-1 rounded-md bg-sunken py-0.5 pr-1 pl-1.5 text-sm"
        oncontextmenu={(e) => app.openMenu(e, [menu.pill(pill, app.pillName(pill))])}
      >
        <KindTag kind={pill.kind} />
        <span class="max-w-64 truncate">{app.pillName(pill)}</span>
        <button
          class="rounded px-1 text-faint hover:bg-line hover:text-ink"
          title="Remove"
          aria-label="Remove {app.pillName(pill)}"
          onclick={(e) => {
            e.stopPropagation();
            app.removePill(i);
            input?.focus();
          }}>×</button
        >
      </span>
    {/each}
    <input
      bind:this={input}
      class="min-w-48 flex-1 bg-transparent py-0.5 text-base outline-none placeholder:text-faint"
      placeholder={app.pills.length ? "" : "Search artists, works, albums …"}
      value={app.text}
      oninput={(e) => app.setText(e.currentTarget.value)}
      onblur={() => setTimeout(() => app.closeSuggestions(), 150)}
      {onkeydown}
      role="combobox"
      aria-expanded={app.suggestions.length > 0}
      aria-controls="suggestions"
      aria-autocomplete="list"
      spellcheck="false"
      autocomplete="off"
    />
  </div>

  {#if app.suggestions.length > 0}
    <ul
      bind:this={list}
      id="suggestions"
      role="listbox"
      class="absolute top-full z-20 mt-1 max-h-96 w-full max-w-3xl overflow-y-auto rounded-lg border border-line bg-surface py-1 shadow-lg"
    >
      {#each app.suggestions as s, i}
        {@const by = entityBy(s.entity, app.pills)}
        <li
          role="option"
          aria-selected={i === app.suggestionIndex}
          class="flex cursor-pointer items-center gap-2 px-3 py-1.5 {i === app.suggestionIndex ? 'bg-sunken' : ''}"
          onmousemove={() => (app.suggestionIndex = i)}
          onmousedown={(e) => {
            e.preventDefault(); // keep the focus in the field
            app.pick(i);
          }}
        >
          <span class="flex w-8 shrink-0 justify-center">
            {#if s.entity.type === "album" && app.coverSize}
              <Covers albums={[s.entity]} size="medium" hover={false} />
            {:else}
              <KindTag kind={s.entity.type} />
            {/if}
          </span>
          <span class="truncate">{entityName(s.entity)}</span>
          {#if by}<span class="truncate text-sm text-muted">{by}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>
