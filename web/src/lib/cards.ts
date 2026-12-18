// What an entity card shows, loaded once per entity (ui.md, *Entity card*):
// a recording's card also has its work, fetched alongside.
import * as client from "./client.ts";
import type { Ref } from "./menu.ts";
import type { AlbumDetail, ArtistDetail, RecordingDetail, RecordingTrack, WorkDetail } from "./types.ts";

export type CardData =
  | { type: "artist"; data: ArtistDetail }
  | { type: "work"; data: WorkDetail }
  | { type: "album"; data: AlbumDetail }
  | { type: "recording"; data: RecordingDetail; work: WorkDetail | null }
  | { type: "track"; track: RecordingTrack };

const cache = new Map<string, Promise<CardData>>();

function fetch(ref: Exclude<Ref, { type: "track" }>): Promise<CardData> {
  switch (ref.type) {
    case "artist":
      return client.artist(ref.id).then((data) => ({ type: "artist", data }));
    case "work":
      return client.work(ref.id).then((data) => ({ type: "work", data }));
    case "album":
      return client.album(ref.id).then((data) => ({ type: "album", data }));
    case "recording": {
      const first = ref.workId === null ? null : client.work(ref.workId);
      return client.recording(ref.id).then(async (data) => {
        const work = first ?? (data.summary.work_id === null ? null : client.work(data.summary.work_id));
        return { type: "recording", data, work: await work };
      });
    }
  }
}

/** The data of `ref`; a failed load is not kept. */
export function load(ref: Ref): Promise<CardData> {
  if (ref.type === "track") return Promise.resolve({ type: "track", track: ref.track });
  const key = `${ref.type}:${ref.id}`;
  let p = cache.get(key);
  if (!p) {
    p = fetch(ref);
    cache.set(key, p);
    p.catch(() => cache.delete(key));
  }
  return p;
}
