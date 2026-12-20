// The server's settings, edited in the settings dialog (ui.md, *Settings
// dialog*) and read by the files page: the music directories. One instance
// for the app, so that the page follows what the dialog changes.
import * as client from "./client.ts";
import type { Root } from "./types.ts";

export class SettingsState {
  /** The settings dialog is open. */
  open = $state(false);
  roots: Root[] = $state([]);
  /** Counts the changes of the roots, for pages to reload on. */
  changes = $state(0);
  loaded = $state(false);

  async load() {
    this.roots = (await client.inventorySettings()).roots;
    this.loaded = true;
  }

  /**
   * Replace the music directories. Throws `client.Conflict` if one to remove
   * holds decisions and `force` is not set, with what it holds as message.
   */
  async setRoots(roots: Root[], force = false) {
    this.roots = (await client.setInventorySettings({ roots, force })).roots;
    this.changes++;
  }
}

export const settings = new SettingsState();
