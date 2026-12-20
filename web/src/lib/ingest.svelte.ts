// The state of the files page (INGEST-DASH): what the URL's fragment
// asks for, and what the API says about it. Updating the files, adding
// releases and syncing with MusicBrainz run on the server; the page polls
// their status while they run.
import * as client from "./client.ts";
import { nextStep, parseView, START, viewHash, type Step, type View } from "./ingest.ts";
import { settings } from "./settings.svelte.ts";
import type { AddStatus, CandidateDetail, CandidateList, CollectionRelease, Progress, SyncStatus, UpdateStatus } from "./types.ts";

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
  update: UpdateStatus | null = $state(null);
  /** Null if the server cannot add (no music database). */
  adding: AddStatus | null = $state(null);
  /** Null if the server cannot sync (no music database), or MusicBrainz is not reachable. */
  sync: SyncStatus | null = $state(null);
  releases: CollectionRelease[] = $state([]);
  error: string | null = $state(null);
  /** The release last identified on this page, until it is added or another view is shown. */
  justIdentified: { release_id: string; title: string } | null = $state(null);
  #loads = 0;

  /** Load what `hash` asks for; the settings and job states on the first call. */
  async load(hash: string, first = false) {
    this.view = parseView(hash) ?? START;
    const load = ++this.#loads;
    try {
      if (first) {
        [, this.update, this.adding] = await Promise.all([
          settings.load(),
          client.updateStatus(),
          client.addStatus().catch(() => null),
        ]);
        if (this.update.running || this.adding?.running) this.#poll();
      }
      const { dir, strengths, candidate } = this.view;
      const [progress, overall, list, detail, releases, sync] = await Promise.all([
        client.progress(dir),
        dir === null ? null : client.progress(null),
        client.candidates(strengths, dir, PAGE),
        candidate === null ? null : client.candidate(candidate).catch(() => null),
        client.releases(),
        client.syncStatus().catch(() => null),
      ]);
      if (load !== this.#loads) return; // a later load wins
      [this.progress, this.overall, this.list, this.detail, this.releases, this.sync] = [progress, overall ?? progress, list, detail, releases, sync];
      if (sync?.running) this.#poll();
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
    this.justIdentified = null;
    location.hash = viewHash({ ...this.view, ...change });
  }

  /** Identify the shown candidate's files as its edition `release`, and go back to the candidates, which say so. */
  async identify(candidate: number, release: string, title: string) {
    try {
      await client.identify(candidate, release);
      this.go({ candidate: null });
      this.justIdentified = { release_id: release, title };
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Add releases to the music database, and follow the server taking them in. */
  async add(ids: string[]) {
    this.justIdentified = null;
    try {
      await client.add(ids);
      this.adding = await client.addStatus();
      await this.load(location.hash);
      this.#poll();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Sync the music database with MusicBrainz, and follow the server doing it. */
  async startSync() {
    try {
      this.sync = await client.startSync();
      this.#poll();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Put the pending sync in use. */
  async acceptSync() {
    try {
      this.sync = await client.acceptSync();
      await this.load(location.hash);
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Why adding waits, or null if it can add. */
  get addBlocked(): string | null {
    const s = this.sync;
    if (s?.running) return "Syncing with MusicBrainz…";
    if (s?.pending) return "A sync that changes your collection is pending: accept it first.";
    if (s?.behind) return "MusicBrainz has changed since the music database was built: sync first.";
    return null;
  }

  async startUpdate() {
    try {
      this.update = await client.startUpdate();
      this.#poll();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Releases added that are not searchable. */
  get unsearchable(): CollectionRelease[] {
    return this.releases.filter((r) => r.state === "added" && !r.searchable);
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
      identified: this.releases.filter((r) => r.state === "identified").length,
      stuck: this.adding?.running ? 0 : this.unsearchable.length,
    });
  }

  #polling = false;

  /** Follow running jobs until they end, then reload what they changed. */
  async #poll() {
    if (this.#polling) return;
    this.#polling = true;
    try {
      while (this.update?.running || this.adding?.running || this.sync?.running) {
        await new Promise((r) => setTimeout(r, POLL_MS));
        const [update, adding, sync] = await Promise.all([
          client.updateStatus(),
          this.adding ? client.addStatus() : null,
          this.sync ? client.syncStatus() : null,
        ]);
        const ended = (this.update?.running && !update.running) || (this.adding?.running && !adding?.running) ||
          (this.sync?.running && !sync?.running);
        [this.update, this.adding, this.sync] = [update, adding, sync];
        if (ended) await this.load(location.hash);
      }
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.#polling = false;
    }
  }
}
