// What the entity menu offers (ui.md, *Entity menu*). A menu has a section
// per target; a target is one entity as the menu sees it.
import type { AlbumRef, ArtistRef, Pill, RecordingRow, RecordingTrack } from "./types.ts";

export interface Target {
  /** What it is, in words: "artist", "work", … */
  kind: string;
  name: string;
  /** Its page on musicbrainz.org. */
  url: string;
  /** Set if it can be added to the search. */
  pill: Pill | null;
}

const mb = (type: string, id: string) => `https://musicbrainz.org/${type}/${id}`;

export function artist(a: ArtistRef): Target {
  return { kind: "artist", name: a.name, url: mb("artist", a.id), pill: { kind: "artist", id: a.id } };
}

export function work(id: string, title: string): Target {
  return { kind: "work", name: title, url: mb("work", id), pill: { kind: "work", id } };
}

export function album(a: Pick<AlbumRef, "id" | "title">): Target {
  return { kind: "album", name: a.title, url: mb("release-group", a.id), pill: { kind: "album", id: a.id } };
}

/** A pill's own entity. */
export function pill(p: Pill, name: string): Target {
  if (p.kind === "artist") return artist({ id: p.id, name });
  if (p.kind === "work") return work(p.id, name);
  return album({ id: p.id, title: name });
}

/** What a row's title stands for: its work, and its MB recording if it has
 * a single track. */
export function title(row: RecordingRow): Target[] {
  const out: Target[] = [];
  if (row.work_id !== null) out.push(work(row.work_id, row.work));
  if (row.mb_recording_id !== null) out.push({ kind: "recording", name: row.work, url: mb("recording", row.mb_recording_id), pill: null });
  return out;
}

/** A track of a track list: its MB recording and its works. A part of a
 * work is no pill. */
export function track(t: RecordingTrack): Target[] {
  return [
    { kind: "recording", name: t.title, url: mb("recording", t.mb_recording_id), pill: null },
    ...t.works.map((w) => ({ ...work(w.id, w.title), pill: null })),
  ];
}
