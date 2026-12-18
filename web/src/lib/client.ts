// The API client: the app's only way to its data (D27). Same origin as the
// app; in development Vite proxies `/api`.
import createClient from "openapi-fetch";
import type { paths } from "./api.d.ts";
import type { AlbumDetail, ArtistDetail, WorkDetail, RecordingDetail, Pill, Query, Results, Suggestion } from "./types.ts";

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
