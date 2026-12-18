// Hand-made wire values for the unit tests.
import type { AlbumRow, ArtistRef, Counts, Group, Node, RecordingRow, Role } from "./types.ts";

export const pollini: ArtistRef = { id: "a-pollini", name: "Maurizio Pollini" };
export const bpo: ArtistRef = { id: "a-bpo", name: "Berliner Philharmoniker" };
export const abbado: ArtistRef = { id: "a-abbado", name: "Claudio Abbado" };
export const schoenberg: ArtistRef = { id: "a-schoenberg", name: "Arnold Schönberg" };
export const guest: ArtistRef = { id: "a-guest", name: "A Guest" };

export function rec(id: string, credits: ([ArtistRef, Role] | [ArtistRef, Role, string[]])[], extra: Partial<RecordingRow> = {}): RecordingRow {
  return {
    id,
    work: "Concerto",
    work_id: "w-concerto",
    mb_recording_id: null,
    composer_first: true,
    credits: credits.map(([artist, role, instruments = []]) => ({ artist, role, instruments })),
    year: 1988,
    length_ms: 1150399,
    owned_on: [{ id: "kaiser", title: "Klavier Kaiser", cover: null }],
    tracks: 3,
    ...extra,
  };
}

export const concerto = rec("p1", [
  [pollini, "soloist", ["piano"]],
  [bpo, "ensemble"],
  [abbado, "conductor"],
  [guest, "side", ["celesta", "triangle"]],
  [schoenberg, "composer"],
]);

export function album(id: string, recordings: number): AlbumRow {
  return { id, title: `Album ${id}`, artist: "Various", artists: [], year: 2000, recordings, length_ms: null, cover: null, owned_via: null };
}

export function result(p: RecordingRow, via: string[] = []): Node {
  return { type: "result", row: p, via: via.map((id) => ({ id, title: `Album ${id}`, cover: null })) };
}

/** A group of one key, or of several artists, as the server merges them. */
export function group(by: Group["by"], keys: Group["keys"][number] | Group["keys"], nodes: Node[], matches = nodes.length): Node {
  return { type: "group", by, keys: Array.isArray(keys) ? keys : [keys], indirect: false, matches, length_ms: null, nodes };
}

export const NO_COUNTS: Counts = { albums: 0, recordings: 0, works: 0, composers: 0, performers: 0, indirect: 0 };
