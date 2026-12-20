<!-- The settings dialog (ui.md, *Settings dialog*): the server's settings,
     opened from the cog. The music directories, each to be moved or, after
     saying what is lost, removed; and the languages of names. -->
<script lang="ts">
  import { Dialog } from "@ark-ui/svelte/dialog";
  import { Portal } from "@ark-ui/svelte/portal";
  import * as client from "../lib/client.ts";
  import { base } from "../lib/ingest.ts";
  import { settings } from "../lib/settings.svelte.ts";
  import type { Root } from "../lib/types.ts";
  import { button, danger, input, link } from "../lib/ui.ts";

  /** Files per root path, as last counted; loaded when the dialog opens. */
  let files: Map<string, number> = $state(new Map());
  let newPath = $state("");
  let newName = $state("");
  let error: string | null = $state(null);
  /** The root being moved, with the path typed so far. */
  let moving: { name: string; path: string } | null = $state(null);
  /** The root being removed, and what it holds once the server said so. */
  let removing: { name: string; holds: string | null } | null = $state(null);

  $effect(() => {
    if (!settings.open) return;
    [moving, removing, error] = [null, null, null];
    settings.load().catch((e) => (error = message(e)));
    client
      .progress(null)
      .then((p) => (files = new Map(p.children.map((c) => [c.path, c.counts.all.files]))))
      .catch(() => (files = new Map()));
  });

  const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
  const count = (n: number) => `${n.toLocaleString()} ${n === 1 ? "file" : "files"}`;

  async function change(roots: Root[], force = false): Promise<boolean> {
    try {
      await settings.setRoots(roots, force);
      error = null;
      return true;
    } catch (e) {
      if (e instanceof client.Conflict && removing) removing.holds = e.message;
      else error = message(e);
      return false;
    }
  }

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const path = newPath.trim();
    if (!path) return;
    if (await change([...settings.roots, { name: newName.trim() || base(path), path }])) [newPath, newName] = ["", ""];
  }

  async function move(e: SubmitEvent) {
    e.preventDefault();
    if (!moving) return;
    const { name, path } = moving;
    const to = path.trim();
    const old = settings.roots.find((r) => r.name === name);
    if (!to || to === old?.path) return void (moving = null);
    if (await change(settings.roots.map((r) => (r.name === name ? { name, path: to } : r)))) moving = null;
  }

  async function remove() {
    if (!removing) return;
    const force = removing.holds !== null;
    if (await change(settings.roots.filter((r) => r.name !== removing!.name), force)) removing = null;
  }
</script>

<Dialog.Root open={settings.open} onOpenChange={(e) => (settings.open = e.open)} lazyMount unmountOnExit>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-ink/30" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-start justify-center overflow-auto p-6 pt-[10vh]">
      <Dialog.Content class="w-full max-w-2xl space-y-6 rounded-lg border border-line bg-surface p-5 text-sm text-ink shadow-xl outline-none">
        <div class="flex items-baseline justify-between">
          <Dialog.Title class="text-base font-semibold">Settings</Dialog.Title>
          <Dialog.CloseTrigger class="{link} text-muted">Close</Dialog.CloseTrigger>
        </div>

        <section class="space-y-3" aria-labelledby="settings-roots">
          <div>
            <h3 id="settings-roots" class="font-semibold">Music directories</h3>
            <p class="text-muted">
              Where a scan looks for audio files. Köchel only reads them, it never changes or moves them. A directory keeps its name when it moves.
            </p>
          </div>

          {#if settings.roots.length > 0}
            <ul class="divide-y divide-line rounded-md border border-line">
              {#each settings.roots as r (r.name)}
                <li class="space-y-2 px-3 py-2">
                  {#if moving?.name === r.name}
                    <form class="space-y-2" onsubmit={move}>
                      <label class="block space-y-1">
                        <span class="font-medium">Where are the files of {r.name} now?</span>
                        <!-- svelte-ignore a11y_autofocus -->
                        <input class="{input} w-full font-mono text-xs" bind:value={moving.path} autofocus />
                      </label>
                      <p class="text-xs text-muted">Its files, parks and releases follow; the next scan finds them unchanged.</p>
                      <div class="flex justify-end gap-2">
                        <button type="button" class={button} onclick={() => (moving = null)}>Cancel</button>
                        <button class={button}>Move</button>
                      </div>
                    </form>
                  {:else}
                    <div class="flex items-baseline gap-3">
                      <span class="font-semibold">{r.name}</span>
                      <span class="min-w-0 flex-1 truncate font-mono text-xs text-muted" title={r.path}>{r.path}</span>
                      {#if files.has(r.path)}<span class="shrink-0 text-xs text-faint">{count(files.get(r.path)!)}</span>{/if}
                      <button class="{button} shrink-0 py-0.5 text-xs" disabled={removing !== null} onclick={() => (moving = { name: r.name, path: r.path })}>Move…</button>
                      <button class="{button} shrink-0 py-0.5 text-xs" disabled={removing !== null} onclick={() => (removing = { name: r.name, holds: null })}>Remove…</button>
                    </div>
                    {#if removing?.name === r.name}
                      <div class="space-y-2 rounded-md border border-danger/50 bg-danger/5 p-3" role="alertdialog" aria-labelledby="remove-{r.name}">
                        <p id="remove-{r.name}" class="font-medium">Remove {r.name}?</p>
                        <p>
                          Köchel forgets {files.has(r.path) ? `its ${count(files.get(r.path)!)}` : "its files"}: they are no longer scanned, matched or counted.
                          The files on disk are not touched.
                        </p>
                        {#if removing.holds}
                          <p class="text-danger">{removing.holds}. Releases and parks dropped are gone, also if you add the directory again.</p>
                        {/if}
                        <div class="flex justify-end gap-2">
                          <button class={button} onclick={() => (removing = null)}>Cancel</button>
                          <button class={danger} onclick={remove}>{removing.holds ? "Remove and drop them" : `Remove ${r.name}`}</button>
                        </div>
                      </div>
                    {/if}
                  {/if}
                </li>
              {/each}
            </ul>
          {/if}

          <form class="flex flex-wrap items-end gap-2" onsubmit={add}>
            <label class="flex-1 space-y-1">
              <span class="block text-xs text-muted">Add a directory</span>
              <input bind:value={newPath} placeholder="~/Music or /path/to/music" class="{input} w-full font-mono text-xs" />
            </label>
            <label class="w-36 space-y-1">
              <span class="block text-xs text-muted">named</span>
              <input bind:value={newName} placeholder={newPath.trim() ? base(newPath.trim()) : "name"} class="{input} w-full text-xs" />
            </label>
            <button class={button} disabled={!newPath.trim()}>Add</button>
          </form>
          {#if error}<p class="text-danger">{error}</p>{/if}
        </section>

        <section class="space-y-3" aria-labelledby="settings-languages">
          <div>
            <h3 id="settings-languages" class="font-semibold">Languages of names</h3>
            <p class="text-muted">
              An artist or work is named by its alias in the first of these languages that has one, and found by its aliases in all of them.
              They take effect with the next projection.
            </p>
          </div>
          <label class="block space-y-1">
            <span class="block text-xs text-muted">Languages, in order of preference</span>
            <input class="{input} w-60 font-mono text-xs" placeholder="de, en" disabled />
          </label>
          <p class="text-xs text-faint">Not editable here yet: set <code class="font-mono">languages</code> in <code class="font-mono">collection.yaml</code>.</p>
        </section>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog.Root>
