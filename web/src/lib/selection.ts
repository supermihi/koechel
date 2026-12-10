// The selection state and its place in the URL's query string (D40):
// `?pill=artist:<mbid>&text=…&group=composer,work&hide-indirect`, the names
// of the CLI's options.
import { parsePill, pillKey } from "./display.ts";
import { GROUP_KEYS, type GroupKey, type Pill, type Query } from "./types.ts";

export interface Selection {
  pills: Pill[];
  text: string;
  grouping: GroupKey[];
  hideIndirect: boolean;
}

export function toQuery(s: Selection): Query {
  const text = s.text.trim();
  return { pills: s.pills, text: text || null, grouping: s.grouping, hide_indirect: s.hideIndirect };
}

export function fromSearch(search: string): Selection {
  const params = new URLSearchParams(search);
  const pills = params.getAll("pill").map(parsePill).filter((p): p is Pill => p !== null);
  const grouping: GroupKey[] = [];
  for (const k of (params.get("group") ?? "").split(",")) {
    const key = GROUP_KEYS.find((g) => g === k);
    if (key && !grouping.includes(key)) grouping.push(key);
  }
  return { pills, text: params.get("text") ?? "", grouping, hideIndirect: params.has("hide-indirect") };
}

export function toSearch(s: Selection): string {
  const params = new URLSearchParams();
  for (const p of s.pills) params.append("pill", pillKey(p));
  if (s.text.trim()) params.set("text", s.text);
  if (s.grouping.length) params.set("group", s.grouping.join(","));
  if (s.hideIndirect) params.set("hide-indirect", "");
  const out = params.toString().replace(/=(&|$)/g, "$1").replaceAll("%3A", ":").replaceAll("%2C", ",");
  return out ? `?${out}` : "";
}
