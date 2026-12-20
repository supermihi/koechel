// The state of the ingestion page (INGEST-DASH): what the URL's fragment
// asks for, and what the API says about it. Scans, matches and fetches run on
// the server; the page polls their status while they run.
import * as client from "./client.ts";
import { parseView, viewHash, type View } from "./ingest.ts";
import type {
  CandidateDetail, CandidateList, CollectionRelease, FetchStatus, MatchStatus, Progress, ProjectStatus, Root, ScanStatus,
} from "./types.ts";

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
  releases: CollectionRelease[] = $state([]);
  /** Null if the server cannot fetch (no MusicBrainz mirror). */
  fetch: FetchStatus | null = $state(null);
  projected: ProjectStatus | null = $state(null);
  projecting = $state(false);
  error: string | null = $state(null);
  #loads = 0;

  /** Load what `hash` asks for; the settings and job states on the first call. */
  async load(hash: string, first = false) {
    this.view = parseView(hash) ?? { dir: null, tiers: [], candidate: null };
    const load = ++this.#loads;
    try {
      if (first) {
        [this.roots, this.scan, this.match, this.fetch] = await Promise.all([
          client.inventorySettings().then((s) => s.roots),
          client.scanStatus(),
          client.matchStatus().catch(() => null),
          client.fetchStatus().catch(() => null),
        ]);
        if (this.scan.running || this.match?.running || this.fetch?.running) this.#poll();
      }
      const { dir, tiers, candidate } = this.view;
      const [progress, list, detail, releases] = await Promise.all([
        client.progress(dir),
        client.candidates(tiers, dir),
        candidate === null ? null : client.candidate(candidate).catch(() => null),
        client.releases(),
      ]);
      if (load !== this.#loads) return; // a later load wins
      [this.progress, this.list, this.detail, this.releases] = [progress, list, detail, releases];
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

  /** Take the shown candidate's files as its edition `release`, and go back to the candidates. */
  async confirm(candidate: number, release: string) {
    try {
      await client.confirm(candidate, release);
      this.go({ candidate: null });
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  async approve(ids: string[]) {
    try {
      for (const id of ids) await client.approve(id);
      await this.load(location.hash);
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  async startFetch() {
    await this.#start(async () => (this.fetch = await client.startFetch()));
  }

  async project() {
    this.projecting = true;
    try {
      this.projected = await client.project();
      this.error = null;
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.projecting = false;
    }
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
      while (this.scan?.running || this.match?.running || this.fetch?.running) {
        await new Promise((r) => setTimeout(r, POLL_MS));
        const [scan, match, fetch] = await Promise.all([
          client.scanStatus(),
          this.match ? client.matchStatus() : null,
          this.fetch ? client.fetchStatus() : null,
        ]);
        const ended = (this.scan?.running && !scan.running) || (this.match?.running && !match?.running);
        [this.scan, this.match, this.fetch] = [scan, match, fetch];
        if (ended) await this.load(location.hash);
      }
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.#polling = false;
    }
  }
}
