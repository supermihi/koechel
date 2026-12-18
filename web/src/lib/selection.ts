// The selection state and its place in the URL's query string (D40):
// `?pill=artist:<mbid>&text=…&group=composer,work&sort=work:year,recording:length:desc`,
// the names of the CLI's options.
import { parsePill, pillKey } from "./display.ts";
import { GROUP_KEYS, sortFields, sortLevels, type GroupKey, type Pill, type Query, type Sort } from "./types.ts";

export interface Selection {
  pills: Pill[];
  text: string;
  grouping: GroupKey[];
  /** The levels not ordered by relevance, each at most once. */
  sort: Sort[];
}

export function toQuery(s: Selection): Query {
  const text = s.text.trim();
  return { pills: s.pills, text: text || null, grouping: s.grouping, sort: s.sort };
}

export function fromSearch(search: string): Selection {
  const params = new URLSearchParams(search);
  const pills = params.getAll("pill").map(parsePill).filter((p): p is Pill => p !== null);
  const grouping: GroupKey[] = [];
  for (const k of (params.get("group") ?? "").split(",")) {
    const key = GROUP_KEYS.find((g) => g === k);
    if (key && !grouping.includes(key)) grouping.push(key);
  }
  const sort: Sort[] = [];
  for (const part of (params.get("sort") ?? "").split(",")) {
    const [l, f, dir] = part.split(":");
    const level = sortLevels().find((x) => x === l);
    const by = level && sortFields(level).find(([x]) => x === f)?.[0];
    if (level && by && !sort.some((o) => o.level === level)) sort.push({ level, by, descending: dir === "desc" });
  }
  return { pills, text: params.get("text") ?? "", grouping, sort };
}

export function toSearch(s: Selection): string {
  const params = new URLSearchParams();
  for (const p of s.pills) params.append("pill", pillKey(p));
  if (s.text.trim()) params.set("text", s.text);
  if (s.grouping.length) params.set("group", s.grouping.join(","));
  if (s.sort.length) params.set("sort", s.sort.map((o) => `${o.level}:${o.by}${o.descending ? ":desc" : ""}`).join(","));
  const out = params.toString().replace(/=(&|$)/g, "$1").replaceAll("%3A", ":").replaceAll("%2C", ",");
  return out ? `?${out}` : "";
}
