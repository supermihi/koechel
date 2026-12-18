// The entities a name can stand for, as the entity card (ui.md, *Entity card*)
// takes them: a card has one view per target.
import type { AlbumRef, ArtistRef, Pill, RecordingRow, RecordingTrack } from "./types.ts";

/** What the card loads and shows. */
export type Ref =
  | { type: "artist" | "work" | "album"; id: string }
  /** `workId` is known before the recording is: its work is loaded with it. */
  | { type: "recording"; id: string; workId: string | null }
  /** Shown from what its line holds, nothing is loaded. */
  | { type: "track"; track: RecordingTrack };

export interface Target {
  /** What it is, in words: "artist", "work", … */
  kind: string;
  name: string;
  /** The MusicBrainz page the card opens for it, if it has one. */
  url: string | null;
  /** Set if it can be added to the search. */
  pill: Pill | null;
  ref: Ref;
}

const mb = (type: string, id: string) => `https://musicbrainz.org/${type}/${id}`;

export function artist(a: ArtistRef): Target {
  return { kind: "artist", name: a.name, url: mb("artist", a.id), pill: { kind: "artist", id: a.id }, ref: { type: "artist", id: a.id } };
}

export function work(id: string, title: string): Target {
  return { kind: "work", name: title, url: mb("work", id), pill: { kind: "work", id }, ref: { type: "work", id } };
}

export function album(a: Pick<AlbumRef, "id" | "title">): Target {
  return { kind: "album", name: a.title, url: mb("release-group", a.id), pill: { kind: "album", id: a.id }, ref: { type: "album", id: a.id } };
}

/** A pill's own entity. */
export function pill(p: Pill, name: string): Target {
  if (p.kind === "artist") return artist({ id: p.id, name });
  if (p.kind === "work") return work(p.id, name);
  return album({ id: p.id, title: name });
}

/** What a row's title stands for: its recording. Opening and adding go to its
 * work; a recording without one opens its MB recording, if it has a single
 * track. */
export function title(row: RecordingRow): Target {
  const w = row.work_id === null ? null : work(row.work_id, row.work);
  return {
    kind: "recording",
    name: row.work,
    url: w?.url ?? (row.mb_recording_id === null ? null : mb("recording", row.mb_recording_id)),
    pill: w?.pill ?? null,
    ref: { type: "recording", id: row.id, workId: row.work_id },
  };
}

/** A track of a track list: it opens its MB recording. */
export function track(t: RecordingTrack): Target {
  return { kind: "track", name: t.title, url: mb("recording", t.mb_recording_id), pill: null, ref: { type: "track", track: t } };
}
