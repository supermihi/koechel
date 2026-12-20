// The state of the files page (INGEST-DASH): what the URL's fragment
// asks for, and what the API says about it. Scans, matches and fetches run on
// the server; the page polls their status while they run.
import * as client from "./client.ts";
import { nextStep, parseView, START, viewHash, type Step, type View } from "./ingest.ts";
import { settings } from "./settings.svelte.ts";
import type {
  CandidateDetail, CandidateList, CollectionRelease, FetchStatus, MatchStatus, Progress, ProjectStatus, ScanStatus,
} from "./types.ts";

const POLL_MS = 500;

/** Candidates shown at first, and added by each "show more". */
export const PAGE = 50;

export class IngestState {
  view: View = $state(START);
  /** The chosen directory's progress, and that of all files. */
  progress: Progress | null = $state(null);
  overall: Progress | null = $state(null);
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
  /** A fetch ended after the last projection: the music database is behind. */
  fetchedSinceProject = $state(false);
  error: string | null = $state(null);
  #loads = 0;

  /** Load what `hash` asks for; the settings and job states on the first call. */
  async load(hash: string, first = false) {
    this.view = parseView(hash) ?? START;
    const load = ++this.#loads;
    try {
      if (first) {
        [, this.scan, this.match, this.fetch] = await Promise.all([
          settings.load(),
          client.scanStatus(),
          client.matchStatus().catch(() => null),
          client.fetchStatus().catch(() => null),
        ]);
        if (this.scan.running || this.match?.running || this.fetch?.running) this.#poll();
      }
      const { dir, strengths, candidate } = this.view;
      const [progress, overall, list, detail, releases] = await Promise.all([
        client.progress(dir),
        dir === null ? null : client.progress(null),
        client.candidates(strengths, dir, PAGE),
        candidate === null ? null : client.candidate(candidate).catch(() => null),
        client.releases(),
      ]);
      if (load !== this.#loads) return; // a later load wins
      [this.progress, this.overall, this.list, this.detail, this.releases] = [progress, overall ?? progress, list, detail, releases];
      this.error = null;
    } catch (e) {
      if (load === this.#loads) this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Add the next page of candidates to the list. */
  async more() {
    const list = this.list;
    if (!list) return;
    const load = this.#loads;
    try {
      const next = await client.candidates(this.view.strengths, this.view.dir, PAGE, list.candidates.length);
      if (load !== this.#loads) return; // the view changed meanwhile
      const seen = new Set(list.candidates.map((c) => c.id));
      this.list = { ...next, candidates: [...list.candidates, ...next.candidates.filter((c) => !seen.has(c.id))] };
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Show another view: a new history entry, loaded on `hashchange`. */
  go(change: Partial<View>) {
    location.hash = viewHash({ ...this.view, ...change });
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

  /** The step to take next for the whole collection, or null. */
  get next(): Step | null {
    const t = this.overall?.total;
    if (!t) return null;
    return nextStep({
      roots: settings.roots.length,
      files: t.all.files,
      outdated: this.overall?.outdated ?? false,
      candidateFiles: t.candidates.reduce((n, c) => n + c.amount.files, 0),
      matched: this.releases.filter((r) => r.state === "matched").length,
      approved: this.releases.filter((r) => r.state === "approved").length,
      fetched: this.fetch?.releases ?? null,
      fetchedSinceProject: this.fetchedSinceProject,
    });
  }

  async startFetch() {
    await this.#start(async () => (this.fetch = await client.startFetch()));
  }

  async project() {
    this.projecting = true;
    try {
      this.projected = await client.project();
      this.fetchedSinceProject = false;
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
        if (this.fetch?.running && fetch && !fetch.running && !fetch.failure) this.fetchedSinceProject = true;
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
