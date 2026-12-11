// Hand-made wire values for the unit tests.
import type { AlbumRow, ArtistRef, Group, Node, PerformanceRow, Role } from "./types.ts";

export const pollini: ArtistRef = { id: "a-pollini", name: "Maurizio Pollini" };
export const bpo: ArtistRef = { id: "a-bpo", name: "Berliner Philharmoniker" };
export const abbado: ArtistRef = { id: "a-abbado", name: "Claudio Abbado" };
export const schoenberg: ArtistRef = { id: "a-schoenberg", name: "Arnold Schönberg" };
export const guest: ArtistRef = { id: "a-guest", name: "A Guest" };

export function perf(id: string, credits: [ArtistRef, Role][], extra: Partial<PerformanceRow> = {}): PerformanceRow {
  return {
    id,
    work: "Concerto",
    credits: credits.map(([artist, role]) => ({ artist, role })),
    year: 1988,
    length_ms: 1150399,
    owned_on: ["Klavier Kaiser"],
    ...extra,
  };
}

export const concerto = perf("p1", [
  [pollini, "credited"],
  [pollini, "soloist"],
  [bpo, "credited"],
  [bpo, "ensemble"],
  [abbado, "conductor"],
  [guest, "side"],
  [schoenberg, "credited"],
  [schoenberg, "composer"],
]);

export function album(id: string, performances: number): AlbumRow {
  return { id, title: `Album ${id}`, artist: "Various", artists: [], year: 2000, performances, owned_via: null };
}

export function result(p: PerformanceRow, via: string[] = []): Node {
  return { type: "result", row: { type: "performance", ...p }, via: via.map((id) => ({ id, title: `Album ${id}` })) };
}

export function group(by: Group["by"], key: Group["key"], nodes: Node[], matches = nodes.length): Node {
  return { type: "group", by, key, indirect: false, matches, nodes };
}
