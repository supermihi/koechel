<!-- The entity menu (ui.md): one context menu for the whole app, opened at
     the pointer with the targets of the name that was right-clicked. -->
<script lang="ts">
  import { Menu } from "@ark-ui/svelte/menu";
  import { Portal } from "@ark-ui/svelte/portal";
  import { pillKey } from "../lib/display.ts";
  import type { Target } from "../lib/menu.ts";
  import type { AppState } from "../lib/state.svelte.ts";

  let { app, done }: { app: AppState; done: () => void } = $props();

  const menu = $derived(app.menu);

  function addable(t: Target): boolean {
    return t.pill !== null && !app.pills.some((p) => pillKey(p) === pillKey(t.pill!));
  }

  function select(value: string) {
    const [action, i] = value.split(":");
    const t = menu?.targets[Number(i)];
    if (!t) return;
    if (action === "open") window.open(t.url, "_blank", "noopener");
    else if (t.pill) app.addPill(t.pill, t.name);
  }

  const item = "cursor-pointer rounded-md px-2.5 py-1 outline-none data-highlighted:bg-sunken";
</script>

{#if menu}
  {#key menu}
    <Menu.Root
      defaultOpen
      positioning={{
        placement: "bottom-start",
        gutter: 0,
        getAnchorRect: () => ({ x: menu.x, y: menu.y, width: 0, height: 0 }),
      }}
      onSelect={(d) => select(d.value)}
      onOpenChange={(d) => {
        if (d.open) return;
        app.menu = null;
        done();
      }}
    >
      <Portal>
        <Menu.Positioner>
          <Menu.Content
            class="z-30 max-h-[70vh] max-w-80 min-w-48 overflow-y-auto rounded-lg border border-line bg-surface p-1 text-sm text-ink shadow-lg outline-none"
          >
            {#each menu.targets as t, i}
              {#if i > 0}<Menu.Separator class="my-1 border-line" />{/if}
              <Menu.ItemGroup>
                <Menu.ItemGroupLabel class="block px-2.5 pt-1 pb-0.5">
                  <span class="block text-xs text-faint">{t.kind}</span>
                  <span class="block truncate font-semibold">{t.name}</span>
                </Menu.ItemGroupLabel>
                {#if addable(t)}
                  <Menu.Item value="add:{i}" class={item}>Add to search</Menu.Item>
                {/if}
                <Menu.Item value="open:{i}" class={item}>Open in MusicBrainz</Menu.Item>
              </Menu.ItemGroup>
            {/each}
          </Menu.Content>
        </Menu.Positioner>
      </Portal>
    </Menu.Root>
  {/key}
{/if}
