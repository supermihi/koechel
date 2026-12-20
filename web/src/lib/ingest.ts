// What the files page (INGEST-DASH) shows of the API's progress counts,
// and its place in the URL.
import type { Amount, Ground, ProgressCounts, Strength } from "./types.ts";

/** A part of the files of a directory; every file is in exactly one. */
export type PartKey = "approved" | "matched" | Strength | "unproposed" | "parked" | "unreadable";

export type Part = { key: PartKey; label: string; amount: Amount };

/** How strongly a candidate's files point to a release, the strongest first. */
export const STRENGTHS: Strength[] = ["unique", "ambiguous"];

/** What a strength means, for its tooltip. */
export const STRENGTH_HELP: Record<Strength, string> = {
  unique: "The files fit one release completely, and point to it rather than to any other",
  ambiguous: "The files fit several releases completely and equally well: pick the edition you own",
};

/** How a ground of an edition reads: the ways the files point to the release. */
export const GROUND_LABELS: Record<Ground, string> = {
  release_id: "release ID in the tags",
  mb_track_ids: "track IDs in the tags",
  disc_ids: "disc IDs",
  mb_recording_ids: "recording IDs of all tracks",
  own_directory: "a folder of its own",
};

/** What a part is called. */
export const LABELS: Record<PartKey, string> = {
  approved: "Approved",
  matched: "Confirmed",
  unique: "One release fits",
  ambiguous: "Several releases fit",
  unproposed: "No candidate",
  parked: "Parked",
  unreadable: "Unreadable",
};

/** What the parts are measured by: how many files, how long, how large. */
export type Measure = "files" | "length" | "size";

export const MEASURES: Measure[] = ["files", "length", "size"];

export function measure(a: Amount, m: Measure): number {
  return m === "files" ? a.files : m === "length" ? a.duration_ms : a.bytes;
}

/** An amount by a measure, rounded for an overview: "1,234", "50 h", "12 days", "1.2 TB". */
export function rough(a: Amount, m: Measure): string {
  return m === "files" ? a.files.toLocaleString() : m === "length" ? roughLength(a.duration_ms) : size(a.bytes, 2);
}

/** "40 min", "7 h", "50 h", "12 days": minutes below an hour, hours below three days. */
export function roughLength(ms: number): string {
  const h = ms / 3_600_000;
  if (h < 1) return `${Math.round(ms / 60_000)} min`;
  if (h < 72) return `${Math.round(h)} h`;
  return `${Math.round(h / 24).toLocaleString()} days`;
}

/** The share of `part` in `all`, as a whole percentage; "<1%" rather than "0%" for a little. */
export function share(part: number, all: number): string {
  if (all === 0 || part === 0) return "–";
  const p = (part / all) * 100;
  return p < 1 ? "<1%" : `${Math.round(p)}%`;
}

/** The parts in the order they are shown: the collection's, candidates by strength, then the rest. */
export function parts(c: ProgressCounts): Part[] {
  const of = (key: PartKey, amount: Amount): Part => ({ key, label: LABELS[key], amount });
  return [
    of("approved", c.approved),
    of("matched", c.matched),
    ...STRENGTHS.map((t) => of(t, c.candidates.find((x) => x.strength === t)?.amount ?? zero())),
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

/** "812 KB", "3.4 MB", "1.21 GB" (decimal units, as file managers do), to three significant digits or `digits`. */
export function size(bytes: number, digits = 3): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let v = bytes;
  let u = 0;
  while (v >= 1000 && u < units.length - 1) {
    v /= 1000;
    u++;
  }
  const shown = u === 0 ? 0 : Math.max(0, digits - (v >= 100 ? 3 : v >= 10 ? 2 : 1));
  return `${v.toFixed(shown)} ${units[u]}`;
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
 * `#files?tab=…&dir=…&by=…&strength=…&candidate=…`. A candidate is shown in the review tab.
 */
export type View = { tab: Tab; dir: string | null; by: Measure; strengths: Strength[]; candidate: number | null };

export const START: View = { tab: "files", dir: null, by: "files", strengths: [], candidate: null };

export function parseView(hash: string): View | null {
  const m = /^#files(?:\?(.*))?$/.exec(hash);
  if (!m) return null;
  const q = new URLSearchParams(m[1] ?? "");
  const strengths = STRENGTHS.filter((t) => (q.get("strength") ?? "").split(",").includes(t));
  const by = MEASURES.find((m) => m === q.get("by")) ?? "files";
  const id = Number(q.get("candidate"));
  const candidate = q.has("candidate") && Number.isInteger(id) ? id : null;
  const tab = candidate !== null ? "review" : (TABS.find((t) => t === q.get("tab")) ?? "files");
  return { tab, dir: q.get("dir") || null, by, strengths, candidate };
}

export function viewHash(v: View): string {
  const q = new URLSearchParams();
  if (v.tab !== "files" && v.candidate === null) q.set("tab", v.tab);
  if (v.dir) q.set("dir", v.dir);
  if (v.by !== "files") q.set("by", v.by);
  if (v.strengths.length > 0) q.set("strength", v.strengths.join(","));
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
