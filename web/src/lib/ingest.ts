// What the files page (INGEST-DASH) shows of the API's progress counts,
// and its place in the URL.
import type { Amount, ProgressCounts, Tier } from "./types.ts";

/** A part of the files of a directory; every file is in exactly one. */
export type PartKey = "approved" | "matched" | Tier | "unproposed" | "parked" | "unreadable";

export type Part = { key: PartKey; label: string; amount: Amount };

export const TIERS: Tier[] = ["A", "B", "C", "D"];

/** What the evidence of a tier is, for its tooltip. */
export const TIER_EVIDENCE: Record<Tier, string> = {
  A: "Tier A: the files' tags name the release or its tracks",
  B: "Tier B: the files' disc IDs fit the release",
  C: "Tier C: the files' recording IDs cover the release",
  D: "Tier D: several editions fit equally well; pick yours",
};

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

/** The tabs of the page: the files and their candidates, reviewing them, the music database. */
export type Tab = "files" | "review" | "database";

export const TABS: Tab[] = ["files", "review", "database"];

/**
 * What the page shows, as kept in the URL's fragment:
 * `#files?tab=…&dir=…&tier=…&candidate=…`. A candidate is shown in the review tab.
 */
export type View = { tab: Tab; dir: string | null; tiers: Tier[]; candidate: number | null };

export const START: View = { tab: "files", dir: null, tiers: [], candidate: null };

export function parseView(hash: string): View | null {
  const m = /^#files(?:\?(.*))?$/.exec(hash);
  if (!m) return null;
  const q = new URLSearchParams(m[1] ?? "");
  const tiers = [...(q.get("tier") ?? "")].filter((t): t is Tier => (TIERS as string[]).includes(t));
  const id = Number(q.get("candidate"));
  const candidate = q.has("candidate") && Number.isInteger(id) ? id : null;
  const tab = candidate !== null ? "review" : (TABS.find((t) => t === q.get("tab")) ?? "files");
  return { tab, dir: q.get("dir") || null, tiers, candidate };
}

export function viewHash(v: View): string {
  const q = new URLSearchParams();
  if (v.tab !== "files" && v.candidate === null) q.set("tab", v.tab);
  if (v.dir) q.set("dir", v.dir);
  if (v.tiers.length > 0) q.set("tier", v.tiers.join(""));
  if (v.candidate !== null) q.set("candidate", String(v.candidate));
  const s = q.toString();
  return s ? `#files?${s}` : "#files";
}

/** The steps that take files into the music database, in order. */
export type Step = "scan" | "match" | "review" | "fetch" | "project";

/** The tab whose card holds a step. */
export function tabOf(s: Step): Tab {
  return s === "scan" || s === "match" ? "files" : s === "review" ? "review" : "database";
}

/** What the page knows of where the whole collection stands. */
export type Stand = {
  roots: number;
  files: number;
  /** The last match has not seen all files as they are now. */
  outdated: boolean;
  /** Files in a candidate, waiting to be confirmed. */
  candidateFiles: number;
  /** Releases matched, waiting to be approved. */
  matched: number;
  approved: number;
  /** Approved releases taken by the last fetch since the server started; null if it cannot fetch. */
  fetched: number | null;
  /** A fetch ended after the last projection. */
  fetchedSinceProject: boolean;
};

/**
 * The step to take next, or null if there is none (or no directory to
 * start from). Review comes before fetch, so that a fetch takes everything.
 */
export function nextStep(s: Stand): Step | null {
  if (s.roots === 0) return null;
  if (s.files === 0) return "scan";
  if (s.outdated) return "match";
  if (s.candidateFiles > 0 || s.matched > 0) return "review";
  if (s.fetched !== null && s.approved > s.fetched) return "fetch";
  if (s.fetchedSinceProject) return "project";
  return null;
}
