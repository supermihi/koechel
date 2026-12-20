<!-- The cog in the header: the client's preferences (ui.md, *Settings*), and
     the way to the server's settings in their dialog. A popover rather than a
     menu, as a slider needs the arrow keys. -->
<script lang="ts">
  import { Popover } from "@ark-ui/svelte/popover";
  import { Portal } from "@ark-ui/svelte/portal";
  import { Slider } from "@ark-ui/svelte/slider";
  import { Switch } from "@ark-ui/svelte/switch";
  import { settings } from "../lib/settings.svelte.ts";
  import { COVER_SIZES, type AppState } from "../lib/state.svelte.ts";
  import Icon from "./Icon.svelte";

  let { app }: { app: AppState } = $props();
  let open = $state(false);
</script>

<Popover.Root positioning={{ placement: "bottom-end" }} {open} onOpenChange={(e) => (open = e.open)}>
  <Popover.Trigger
    class="cursor-pointer rounded-md p-1.5 text-muted outline-none hover:bg-sunken hover:text-ink focus-visible:ring-1 focus-visible:ring-accent data-[state=open]:bg-sunken"
  >
    <Icon name="cog" class="size-5" label="Settings" />
  </Popover.Trigger>
  <Portal>
    <Popover.Positioner>
      <Popover.Content class="z-30 w-64 space-y-4 rounded-lg border border-line bg-surface p-3 text-sm text-ink shadow-lg outline-none">
        <Switch.Root
          checked={app.zen}
          onCheckedChange={(e) => app.setZen(e.checked)}
          class="flex cursor-pointer items-center justify-between"
        >
          <Switch.Label>Zen</Switch.Label>
          <Switch.Control class="flex h-4 w-7 rounded-full bg-line-strong p-0.5 transition-colors data-[state=checked]:bg-primary data-focus-visible:ring-1 data-focus-visible:ring-accent">
            <Switch.Thumb class="size-3 rounded-full bg-surface transition-transform data-[state=checked]:translate-x-3" />
          </Switch.Control>
          <Switch.HiddenInput />
        </Switch.Root>
        <Slider.Root
          min={0}
          max={COVER_SIZES.length - 1}
          step={1}
          value={[COVER_SIZES.indexOf(app.coverSize)]}
          onValueChange={(e) => app.setCoverSize(COVER_SIZES[e.value[0]!]!)}
          thumbAlignment="contain"
          class="space-y-1.5"
        >
          <div class="flex justify-between">
            <Slider.Label>Album covers</Slider.Label>
            <span class="text-faint">{app.coverSize ? `${app.coverSize} px` : "off"}</span>
          </div>
          <Slider.Control class="relative flex h-4 cursor-pointer items-center">
            <Slider.Track class="h-1 flex-1 overflow-hidden rounded-full bg-line-strong">
              <Slider.Range class="h-full bg-primary" />
            </Slider.Track>
            <Slider.Thumb index={0} class="size-4 rounded-full border-2 border-primary bg-surface outline-none focus-visible:ring-1 focus-visible:ring-accent">
              <Slider.HiddenInput />
            </Slider.Thumb>
          </Slider.Control>
        </Slider.Root>
        <button
          class="-mx-3 -mb-3 flex w-[calc(100%+1.5rem)] cursor-pointer items-center justify-between rounded-b-lg border-t border-line px-3 py-2 text-left outline-none hover:bg-sunken focus-visible:ring-1 focus-visible:ring-accent"
          onclick={() => {
            open = false;
            settings.open = true;
          }}
        >Settings…<span class="text-xs text-faint">music directories, languages</span></button>
      </Popover.Content>
    </Popover.Positioner>
  </Portal>
</Popover.Root>
