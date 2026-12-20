// What the ingestion page (INGEST-DASH) shows of the API's progress counts,
// and its place in the URL.
import type { Amount, ProgressCounts, Tier } from "./types.ts";

/** A part of the files of a directory; every file is in exactly one. */
export type PartKey = "approved" | "matched" | Tier | "unproposed" | "parked" | "unreadable";

export type Part = { key: PartKey; label: string; amount: Amount };

export const TIERS: Tier[] = ["A", "B", "C", "D"];

const LABELS: Record<PartKey, string> = {
  approved: "Approved",
  matched: "Matched, not approved",
  A: "Tier A: release or track IDs",
  B: "Tier B: disc IDs",
  C: "Tier C: recording IDs",
  D: "Tier D: several editions",
  unproposed: "No candidate",
  parked: "Parked",
  unreadable: "Unreadable",
};

/** The parts in the order they are shown: the collection's, candidates by tier, then the rest. */
export function parts(c: ProgressCounts): Part[] {
  const of = (key: PartKey, amount: Amount): Part => ({ key, label: LABELS[key], amount });
  return [
    of("approved", c.approved),
    of("matched", c.matched),
    ...TIERS.map((t) => of(t, c.candidates.find((x) => x.tier === t)?.amount ?? zero())),
    of("unproposed", c.unproposed),
    of("parked", c.parked),
    of("unreadable", c.unreadable),
  ];
}

export function zero(): Amount {
  return { files: 0, duration_ms: 0, bytes: 0 };
}

/** Files that are neither parked nor approved: what is left to do. */
export function left(c: ProgressCounts): number {
  return c.all.files - c.parked.files - c.approved.files;
}

/** "812 KB", "3.4 MB", "1.21 GB" (decimal units, as file managers do). */
export function size(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let v = bytes;
  let u = 0;
  while (v >= 1000 && u < units.length - 1) {
    v /= 1000;
    u++;
  }
  const digits = u === 0 || v >= 100 ? 0 : v >= 10 ? 1 : 2;
  return `${v.toFixed(digits)} ${units[u]}`;
}

/** The last component of a path, for a row under its parent. */
export function base(path: string): string {
  const p = path.replace(/\/+$/, "");
  return p.slice(p.lastIndexOf("/") + 1) || p;
}

/** The directories from a root down to `path`, for a breadcrumb. */
export function trail(roots: string[], path: string): string[] {
  const root = roots.filter((r) => path === r || path.startsWith(`${r}/`)).sort((a, b) => b.length - a.length)[0];
  if (root === undefined) return [path];
  const out = [root];
  for (const name of path.slice(root.length).split("/").filter(Boolean)) out.push(`${out.at(-1)}/${name}`);
  return out;
}

/** What the page shows, as kept in the URL's fragment: `#ingest?dir=…&tier=…&candidate=…`. */
export type View = { dir: string | null; tiers: Tier[]; candidate: number | null };

export function parseView(hash: string): View | null {
  const m = /^#ingest(?:\?(.*))?$/.exec(hash);
  if (!m) return null;
  const q = new URLSearchParams(m[1] ?? "");
  const tiers = [...(q.get("tier") ?? "")].filter((t): t is Tier => (TIERS as string[]).includes(t));
  const id = Number(q.get("candidate"));
  return { dir: q.get("dir") || null, tiers, candidate: q.has("candidate") && Number.isInteger(id) ? id : null };
}

export function viewHash(v: View): string {
  const q = new URLSearchParams();
  if (v.dir) q.set("dir", v.dir);
  if (v.tiers.length > 0) q.set("tier", v.tiers.join(""));
  if (v.candidate !== null) q.set("candidate", String(v.candidate));
  const s = q.toString();
  return s ? `#ingest?${s}` : "#ingest";
}
