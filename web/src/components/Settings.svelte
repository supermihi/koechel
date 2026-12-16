<!-- The cog in the header: the client's preferences (ui.md, *Settings*). -->
<script lang="ts">
  import { Menu } from "@ark-ui/svelte/menu";
  import { Portal } from "@ark-ui/svelte/portal";
  import type { AppState } from "../lib/state.svelte.ts";
  import Icon from "./Icon.svelte";

  let { app }: { app: AppState } = $props();
</script>

<Menu.Root positioning={{ placement: "bottom-end" }}>
  <Menu.Trigger
    class="cursor-pointer rounded-md p-1.5 text-muted outline-none hover:bg-sunken hover:text-ink focus-visible:ring-1 focus-visible:ring-accent data-[state=open]:bg-sunken"
  >
    <Icon name="cog" class="size-5" label="Settings" />
  </Menu.Trigger>
  <Portal>
    <Menu.Positioner>
      <Menu.Content class="z-30 min-w-40 rounded-lg border border-line bg-surface p-1 text-sm text-ink shadow-lg outline-none">
        <Menu.CheckboxItem
          value="zen"
          checked={app.zen}
          onCheckedChange={(on) => app.setZen(on)}
          closeOnSelect={false}
          class="flex cursor-pointer items-center justify-between gap-6 rounded-md px-2.5 py-1.5 outline-none data-highlighted:bg-sunken"
        >
          <Menu.ItemText>Zen</Menu.ItemText>
          <span class="flex h-4 w-7 rounded-full p-0.5 transition-colors {app.zen ? 'bg-primary' : 'bg-line-strong'}">
            <span class="size-3 rounded-full bg-surface transition-transform {app.zen ? 'translate-x-3' : ''}"></span>
          </span>
        </Menu.CheckboxItem>
      </Menu.Content>
    </Menu.Positioner>
  </Portal>
</Menu.Root>
