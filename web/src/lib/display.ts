// Display rules: which credits a row shows, and how values are written. A
// port of the helpers in crates/api (lib.rs, outline.rs) and the TUI's
// ui.rs; which credits to show is a client concern (D30).
import type { ArtistRef, Entity, GroupKey, OwnedCopy, PerformanceDetail, PerformanceRecording, PerformanceRow, Pill, Role } from "./types.ts";

export function pillKey(p: Pill): string {
  return `${p.kind}:${p.id}`;
}

export function parsePill(s: string): Pill | null {
  const i = s.indexOf(":");
  const kind = s.slice(0, i);
  const id = s.slice(i + 1);
  if (i < 0 || !id) return null;
  if (kind === "artist" || kind === "work" || kind === "album") return { kind, id };
  return null;
}

export function entityPill(e: Entity): Pill {
  return { kind: e.type, id: e.id };
}

export function entityName(e: Entity): string {
  return e.type === "artist" ? e.name : e.title;
}

/** What tells the entity apart from others of the same name: a work's
 * composers (without those that are `pills`), an album's artist credit;
 * empty for artists. */
export function entityBy(e: Entity, pills: Pill[]): string {
  switch (e.type) {
    case "artist":
      return "";
    case "work":
      return names(withoutPills(e.composers, pills), ", ");
    case "album":
      return e.artist;
  }
}

/** Artists credited in any of `roles`, ordered by `roles` first, each once. */
export function artists(p: PerformanceRow, roles: Role[]): ArtistRef[] {
  const out: ArtistRef[] = [];
  for (const role of roles) {
    for (const c of p.credits) {
      if (c.role === role && !out.some((a) => a.id === c.artist.id)) out.push(c.artist);
    }
  }
  return out;
}

export function composers(p: PerformanceRow): ArtistRef[] {
  return artists(p, ["composer"]);
}

const PERFORMING: Role[] = ["conductor", "ensemble", "soloist", "performer"];

/** The main performers (D32) in artist-credit order, each once: no side
 * performers, and no artists only credited who are composer or lyricist as
 * well. */
export function performers(p: PerformanceRow): ArtistRef[] {
  const writers = artists(p, ["composer", "lyricist"]);
  const performs = (a: ArtistRef) => p.credits.some((c) => c.artist.id === a.id && PERFORMING.includes(c.role));
  const out: ArtistRef[] = [];
  for (const c of p.credits) {
    const main =
      c.role === "credited"
        ? !writers.some((w) => w.id === c.artist.id) || performs(c.artist)
        : PERFORMING.includes(c.role);
    if (main && !out.some((o) => o.id === c.artist.id)) out.push(c.artist);
  }
  return out;
}

/** The role a main performer is shown with: the first of conductor,
 * ensemble, soloist they are credited in, else performer. */
export function performerRole(p: PerformanceRow, a: ArtistRef): "conductor" | "ensemble" | "soloist" | "performer" {
  const roles = p.credits.filter((c) => c.artist.id === a.id).map((c) => c.role);
  for (const r of ["conductor", "ensemble", "soloist"] as const) if (roles.includes(r)) return r;
  return "performer";
}

/** The side performers (D32): guests, session players, sidemen. */
export function sidePerformers(p: PerformanceRow): ArtistRef[] {
  return artists(p, ["side"]);
}

/** "Composer: work", leaving out composers that are `pills`. */
export function title(p: PerformanceRow, pills: Pill[]): string {
  const c = withoutPills(composers(p), pills);
  return c.length ? `${names(c, ", ")}: ${p.work}` : p.work;
}

export function withoutPills(list: ArtistRef[], pills: Pill[]): ArtistRef[] {
  return list.filter((a) => !pills.some((p) => p.kind === "artist" && p.id === a.id));
}

export function names(list: ArtistRef[], sep: string): string {
  return list.map((a) => a.name).join(sep);
}

/** The recordings worth listing: none if it is a single one named like the
 * work, which its row already says. */
export function listedRecordings(p: PerformanceDetail): PerformanceRecording[] {
  const [only, ...more] = p.recordings;
  return only && more.length === 0 && only.title === p.summary.work ? [] : p.recordings;
}

/** Track positions as consecutive ranges per disc: "5-2–4, 6-1". */
export function trackRanges(c: OwnedCopy): string {
  const ranges: [number, number, number][] = [];
  for (const t of c.tracks) {
    const last = ranges.at(-1);
    if (last && last[0] === t.disc && last[2] + 1 === t.position) last[2] = t.position;
    else ranges.push([t.disc, t.position, t.position]);
  }
  return ranges.map(([d, a, b]) => (a === b ? `${d}-${a}` : `${d}-${a}–${b}`)).join(", ");
}

/** "1 album", "2 albums". */
export function count(n: number, noun: string): string {
  return `${n} ${noun}${n === 1 ? "" : "s"}`;
}

export function year(y: number | null): string {
  return y === null ? "?" : String(y);
}

/** "4:05", "1:02:03". */
export function duration(ms: number | null): string {
  if (ms === null) return "";
  const s = Math.floor(ms / 1000);
  const mm = String(Math.floor(s / 60) % 60).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return s >= 3600 ? `${Math.floor(s / 3600)}:${mm}:${ss}` : `${Math.floor(s / 60)}:${ss}`;
}

/** "composer › work"; empty for no grouping. */
export function groupingName(keys: GroupKey[]): string {
  return keys.join(" › ");
}
