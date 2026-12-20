// The API client: the app's only way to its data (D27). Same origin as the
// app; in development Vite proxies `/api`.
import createClient from "openapi-fetch";
import type { paths } from "./api.d.ts";
import type {
  AddStatus, SyncStatus, AlbumDetail, ArtistDetail, CandidateDetail, CandidateList, CollectionRelease, InventorySettings, InventorySettingsChange,
  Pill, Progress, Query,
  RecordingDetail, Results, Suggestion, Strength, UpdateStatus, WorkDetail,
} from "./types.ts";

const api = createClient<paths>({ baseUrl: globalThis.location?.origin ?? "" });

function ok<T>(r: { data?: T; error?: { error: string } | undefined; response: Response }): T {
  if (r.data === undefined) throw new Error(r.error?.error ?? `${r.response.status} ${r.response.statusText}`);
  return r.data;
}

export async function suggest(query: Query): Promise<Suggestion[]> {
  return ok(await api.POST("/api/suggest", { body: query }));
}

export async function results(query: Query): Promise<Results> {
  return ok(await api.POST("/api/results", { body: query }));
}

export async function recording(id: string): Promise<RecordingDetail> {
  return ok(await api.GET("/api/recordings/{id}", { params: { path: { id } } }));
}

export async function artist(id: string): Promise<ArtistDetail> {
  return ok(await api.GET("/api/artists/{id}", { params: { path: { id } } }));
}

export async function work(id: string): Promise<WorkDetail> {
  return ok(await api.GET("/api/works/{id}", { params: { path: { id } } }));
}

export async function album(id: string): Promise<AlbumDetail> {
  return ok(await api.GET("/api/albums/{id}", { params: { path: { id } } }));
}

/** The display name of a pill's entity; `null` if it does not exist. */
export async function pillName(pill: Pill): Promise<string | null> {
  const path = { params: { path: { id: pill.id } } };
  const r =
    pill.kind === "artist"
      ? await api.GET("/api/artists/{id}", path).then((r) => ({ ...r, name: r.data?.name }))
      : pill.kind === "work"
        ? await api.GET("/api/works/{id}", path).then((r) => ({ ...r, name: r.data?.name }))
        : await api.GET("/api/albums/{id}", path).then((r) => ({ ...r, name: r.data?.summary.title }));
  if (r.response.status === 404) return null;
  if (r.name === undefined) throw new Error(r.error?.error ?? r.response.statusText);
  return r.name;
}

export async function inventorySettings(): Promise<InventorySettings> {
  return ok(await api.GET("/api/inventory/settings"));
}

/** Where a directory, or the whole inventory, stands in ingestion. */
export async function progress(path: string | null): Promise<Progress> {
  return ok(await api.GET("/api/inventory/progress", { params: { query: path ? { path } : {} } }));
}

export async function updateStatus(): Promise<UpdateStatus> {
  return ok(await api.GET("/api/update"));
}

/** Update the files: a scan, then a match. */
export async function startUpdate(): Promise<UpdateStatus> {
  return ok(await api.POST("/api/update", { body: { full: false } }));
}

/** At most `limit` of the candidates of these strengths (all if none) with a file in `path`, from `offset` on. */
export async function candidates(strengths: Strength[], path: string | null, limit: number, offset = 0): Promise<CandidateList> {
  const query: { strengths?: string; path?: string; limit: number; offset?: number } = { limit };
  if (strengths.length > 0) query.strengths = strengths.join(",");
  if (path) query.path = path;
  if (offset > 0) query.offset = offset;
  return ok(await api.GET("/api/candidates", { params: { query } }));
}

export async function candidate(id: number): Promise<CandidateDetail> {
  return ok(await api.GET("/api/candidates/{id}", { params: { path: { id } } }));
}

/** Identify a candidate's files as `release_id`, one of its editions. */
export async function identify(candidate: number, release_id: string): Promise<CollectionRelease> {
  return ok(await api.POST("/api/candidates/{id}/identify", { params: { path: { id: candidate } }, body: { release_id } }));
}

export async function releases(): Promise<CollectionRelease[]> {
  return ok(await api.GET("/api/releases"));
}

/** Add releases to the music database; a job on the server takes them in. */
export async function add(release_ids: string[]): Promise<CollectionRelease[]> {
  return ok(await api.POST("/api/releases/add", { body: { release_ids } }));
}

export async function addStatus(): Promise<AddStatus> {
  return ok(await api.GET("/api/releases/add"));
}

/** Whether MusicBrainz has changed since the music database was built, and the sync. */
export async function syncStatus(): Promise<SyncStatus> {
  return ok(await api.GET("/api/sync"));
}

/** Start a sync with MusicBrainz; a job on the server runs it. */
export async function startSync(): Promise<SyncStatus> {
  return ok(await api.POST("/api/sync"));
}

/** Put the pending sync in use. */
export async function acceptSync(): Promise<SyncStatus> {
  return ok(await api.POST("/api/sync/accept"));
}

/** A request the server refused because it would drop the user's decisions; `force` overrides it. */
export class Conflict extends Error {}

/** Replace the inventory settings; the server answers with canonical paths, or why they do not fit. */
export async function setInventorySettings(change: InventorySettingsChange): Promise<InventorySettings> {
  const r = await api.PUT("/api/inventory/settings", { body: change });
  if (r.response.status === 409) throw new Conflict(r.error?.error ?? "conflict");
  return ok(r);
}
