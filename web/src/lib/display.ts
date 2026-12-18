// Display rules: which credits a row shows, and how values are written.
import type { ArtistRef, Entity, GroupKey, RecordingRow, PerformingRole, Pill, Role } from "./types.ts";
import { isPerforming, isPillKind } from "./types.ts";

export function pillKey(p: Pill): string {
  return `${p.kind}:${p.id}`;
}

export function parsePill(s: string): Pill | null {
  const i = s.indexOf(":");
  const kind = s.slice(0, i);
  const id = s.slice(i + 1);
  if (i < 0 || !id || !isPillKind(kind)) return null;
  return { kind, id };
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
export function artists(p: RecordingRow, roles: Role[]): ArtistRef[] {
  const out: ArtistRef[] = [];
  for (const role of roles) {
    for (const c of p.credits) {
      if (c.role === role && !out.some((a) => a.id === c.artist.id)) out.push(c.artist);
    }
  }
  return out;
}

export function composers(p: RecordingRow): ArtistRef[] {
  return artists(p, ["composer"]);
}

/** The main performers (D32): those with a performing role, in the
 * server's order (artist-credit order), each once. */
export function performers(p: RecordingRow): ArtistRef[] {
  const out: ArtistRef[] = [];
  for (const c of p.credits) {
    if (isPerforming(c.role) && !out.some((o) => o.id === c.artist.id)) out.push(c.artist);
  }
  return out;
}

/** The role a main performer is shown with: the first of conductor,
 * ensemble, soloist they are credited in, else performer. */
export function performerRole(p: RecordingRow, a: ArtistRef): PerformingRole {
  const roles = p.credits.filter((c) => c.artist.id === a.id).map((c) => c.role);
  const order = ["conductor", "ensemble", "soloist"] satisfies Exclude<PerformingRole, "performer">[];
  return order.find((r) => roles.includes(r)) ?? "performer";
}

/** The instruments an artist is credited with in any of `roles`, each
 * once, in credit order. */
export function instruments(p: RecordingRow, a: ArtistRef, roles: Role[]): string[] {
  const out: string[] = [];
  for (const c of p.credits) {
    if (c.artist.id !== a.id || !roles.includes(c.role)) continue;
    for (const i of c.instruments) if (!out.includes(i)) out.push(i);
  }
  return out;
}

/** Keyboard instruments, by a word of their MB name. */
const KEYBOARD = /\b(piano|pianoforte|fortepiano|harpsichord|clavichord|organ|celesta|keyboard|harmonium|virginals?|spinet|synthesizer|clavinet)\b/i;

/** The icon a main performer is shown with: their role's, but a keyboard
 * for a soloist or performer who plays only keyboards. */
export function performerIcon(p: RecordingRow, a: ArtistRef): "keyboard" | Exclude<PerformingRole, "performer"> | "artist" {
  const role = performerRole(p, a);
  if (role === "conductor" || role === "ensemble") return role;
  const played = instruments(p, a, [role]);
  if (played.length && played.every((i) => KEYBOARD.test(i))) return "keyboard";
  return role === "soloist" ? "soloist" : "artist";
}

/** "soloist, piano": a main performer's role and instruments. */
export function performerLabel(p: RecordingRow, a: ArtistRef): string {
  const role = performerRole(p, a);
  return [role, ...instruments(p, a, [role])].join(", ");
}

/** Side performers by name, each with their instruments: "A (piano), B". */
export function sideNames(p: RecordingRow, side: ArtistRef[]): string {
  return side
    .map((a) => {
      const i = instruments(p, a, ["side"]);
      return i.length ? `${a.name} (${i.join(", ")})` : a.name;
    })
    .join(", ");
}

/** Side performers as far as they fit: all of them, else the first ones and
 * the number of the others, "with A (piano) and 4 others", else only their
 * number, "with 5 others". */
export function sideText(p: RecordingRow, side: ArtistRef[], fits: (s: string) => boolean): string {
  for (let n = side.length; n > 0; n--) {
    const rest = side.length - n;
    const s = `with ${sideNames(p, side.slice(0, n))}${rest ? ` and ${count(rest, "other")}` : ""}`;
    if (fits(s)) return s;
  }
  return `with ${count(side.length, "other")}`;
}

/** The side performers (D32): guests, session players, sidemen. */
export function sidePerformers(p: RecordingRow): ArtistRef[] {
  return artists(p, ["side"]);
}

/** "Composer: work" if the work is composer-first, else "work – Composer";
 * without composers that are `pills`. */
export function title(p: RecordingRow, pills: Pill[]): string {
  const c = withoutPills(composers(p), pills);
  if (!c.length) return p.work;
  return p.composer_first ? `${names(c, ", ")}: ${p.work}` : `${p.work} – ${names(c, ", ")}`;
}

export function withoutPills(list: ArtistRef[], pills: Pill[]): ArtistRef[] {
  return list.filter((a) => !pills.some((p) => p.kind === "artist" && p.id === a.id));
}

export function names(list: ArtistRef[], sep: string): string {
  return list.map((a) => a.name).join(sep);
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

/** A total length: "42 min", "11 h 20 min". */
export function totalLength(ms: number): string {
  const min = Math.round(ms / 60000);
  return min < 60 ? `${min} min` : `${Math.floor(min / 60)} h ${min % 60} min`;
}

/** "composer › work"; empty for no grouping. */
export function groupingName(keys: GroupKey[]): string {
  return keys.join(" › ");
}
