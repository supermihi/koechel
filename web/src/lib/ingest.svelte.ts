// The state of the ingestion page (INGEST-DASH): what the URL's fragment
// asks for, and what the API says about it. Scans and matches run on the
// server; the page polls their status while they run.
import * as client from "./client.ts";
import { parseView, viewHash, type View } from "./ingest.ts";
import type { CandidateDetail, CandidateList, MatchStatus, Progress, Root, ScanStatus } from "./types.ts";

const POLL_MS = 500;

export class IngestState {
  view: View = $state({ dir: null, tiers: [], candidate: null });
  roots: Root[] = $state([]);
  progress: Progress | null = $state(null);
  list: CandidateList | null = $state(null);
  detail: CandidateDetail | null = $state(null);
  scan: ScanStatus | null = $state(null);
  /** Null if the server cannot match (no MusicBrainz). */
  match: MatchStatus | null = $state(null);
  error: string | null = $state(null);
  #loads = 0;

  /** Load what `hash` asks for; the settings and job states on the first call. */
  async load(hash: string, first = false) {
    this.view = parseView(hash) ?? { dir: null, tiers: [], candidate: null };
    const load = ++this.#loads;
    try {
      if (first) {
        [this.roots, this.scan, this.match] = await Promise.all([
          client.inventorySettings().then((s) => s.roots),
          client.scanStatus(),
          client.matchStatus().catch(() => null),
        ]);
        if (this.scan.running) this.#poll();
        if (this.match?.running) this.#poll();
      }
      const { dir, tiers, candidate } = this.view;
      const [progress, list, detail] = await Promise.all([
        client.progress(dir),
        client.candidates(tiers, dir),
        candidate === null ? null : client.candidate(candidate).catch(() => null),
      ]);
      if (load !== this.#loads) return; // a later load wins
      [this.progress, this.list, this.detail] = [progress, list, detail];
      this.error = null;
    } catch (e) {
      if (load === this.#loads) this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Show another view: a new history entry, loaded on `hashchange`. */
  go(change: Partial<View>) {
    location.hash = viewHash({ ...this.view, ...change });
  }

  /**
   * Replace the music directories; returns why they do not fit, or null.
   * Removing roots that hold decisions needs `confirm` to agree to drop them.
   */
  async setRoots(roots: Root[], confirm: (why: string) => boolean): Promise<string | null> {
    try {
      try {
        this.roots = (await client.setInventorySettings({ roots, force: false })).roots;
      } catch (e) {
        if (!(e instanceof client.Conflict) || !confirm(e.message)) throw e;
        this.roots = (await client.setInventorySettings({ roots, force: true })).roots;
      }
    } catch (e) {
      return e instanceof Error ? e.message : String(e);
    }
    await this.load(location.hash);
    return null;
  }

  async startScan() {
    await this.#start(async () => (this.scan = await client.startScan()));
  }

  async startMatch() {
    await this.#start(async () => (this.match = await client.startMatch()));
  }

  async #start(start: () => Promise<unknown>) {
    try {
      await start();
      this.#poll();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  #polling = false;

  /** Follow running jobs until they end, then reload what they changed. */
  async #poll() {
    if (this.#polling) return;
    this.#polling = true;
    try {
      while (this.scan?.running || this.match?.running) {
        await new Promise((r) => setTimeout(r, POLL_MS));
        const [scan, match] = await Promise.all([client.scanStatus(), this.match ? client.matchStatus() : null]);
        const ended = (this.scan?.running && !scan.running) || (this.match?.running && !match?.running);
        [this.scan, this.match] = [scan, match];
        if (ended) await this.load(location.hash);
      }
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.#polling = false;
    }
  }
}
