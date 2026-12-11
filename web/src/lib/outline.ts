// The result tree as lines: headers, rows and dividers before the results
// without a key. A port of crates/api/src/outline.rs.
import { count, entityPill, pillKey } from "./display.ts";
import type { Group, GroupKey, Node, Pill, ResultNode, Results, Row } from "./types.ts";

export type Item =
  /** The results that follow at this level do not have this key. */
  | { type: "divider"; key: GroupKey }
  | { type: "group"; group: Group }
  | { type: "result"; result: ResultNode };

export interface Line {
  item: Item;
  /** Identifies the line in the tree, also across queries. */
  path: string;
  /** The path of the enclosing group. */
  parent: string | null;
  /** The number of enclosing groups. */
  depth: number;
  /** The keys of the enclosing groups. */
  within: Pill[];
}

/** Kind and id of a line's entity, e.g. `performance:…`; null for dividers. */
export function lineEntity(l: Line): string | null {
  switch (l.item.type) {
    case "divider":
      return null;
    case "group":
      return pillKey(entityPill(l.item.group.key));
    case "result":
      return rowKey(l.item.result.row);
  }
}

export function isIndirect(l: Line): boolean {
  switch (l.item.type) {
    case "divider":
      return false;
    case "group":
      return l.item.group.indirect;
    case "result":
      return l.item.result.via.length > 0;
  }
}

/** Whom the line does not need to name: `pills` and the enclosing groups. */
export function known(l: Line, pills: Pill[]): Pill[] {
  return [...pills, ...l.within];
}

/** Whether an enclosing group is of this kind. */
export function withinKind(l: Line, kind: Pill["kind"]): boolean {
  return l.within.some((p) => p.kind === kind);
}

/** "via album …", for results that are indirect by an album's title. */
export function via(l: Line): string | null {
  if (l.item.type !== "result" || l.item.result.via.length === 0) return null;
  return `via album ${l.item.result.via.map((a) => a.title).join(", ")}`;
}

export function rowKey(row: Row): string {
  return `${row.type}:${row.id}`;
}

/** What is counted: group keys, album rows or performances. Clients show
 * it as a word or an icon. */
export type Counted = GroupKey | "ungrouped album" | "performance";

/** A number of things, `of` a total if only some match. */
export interface Count {
  n: number;
  of?: number;
  what: Counted;
}

/** "3 performances", "2 of 5 performances". */
export function countText(c: Count): string {
  return c.of === undefined ? count(c.n, c.what) : `${c.n} of ${count(c.of, c.what)}`;
}

/** What a group's header counts: its performances, for an album only if
 * not all of them match; null for complete albums. */
export function groupCount(g: Group): Count | null {
  if (g.key.type !== "album") return { n: g.matches, what: "performance" };
  if (g.matches === 0 || g.matches >= g.key.performances) return null;
  return { n: g.matches, of: g.key.performances, what: "performance" };
}

/** The text of a divider. Pills are no performer keys, hence "other". */
export function dividerText(key: GroupKey, pills: Pill[]): string {
  // Every performance is on some album, but that may be hidden.
  if (key === "album") return "not on a matching album";
  const other = key === "performer" && pills.some((p) => p.kind === "artist");
  return `no ${other ? "other " : ""}${key}`;
}

/** The lines of the tree, as grouped by `keys` (those of the query), with the
 * contents of the groups whose path is `open`. */
export function outline(results: Results, keys: GroupKey[], open: (path: string) => boolean): Line[] {
  const out: Line[] = [];
  level(results.nodes, keys, [], null, open, out);
  return out;
}

function level(
  nodes: Node[],
  keys: GroupKey[],
  within: Pill[],
  parent: string | null,
  open: (path: string) => boolean,
  out: Line[],
) {
  const line = (item: Item, id: string): Line => ({
    item,
    path: parent === null ? id : `${parent}/${id}`,
    parent,
    depth: within.length,
    within,
  });
  let rest = keys;
  for (const n of nodes) {
    // A node that is no group by the level's key starts the keyless ones.
    while (rest.length > 0) {
      const key = rest[0]!;
      if (n.type === "group" && n.by === key) break;
      out.push(line({ type: "divider", key }, `no ${key}`));
      rest = rest.slice(1);
    }
    if (n.type === "group") {
      const pill = entityPill(n.key);
      const header = line({ type: "group", group: n }, `${n.by}=${pillKey(pill)}`);
      out.push(header);
      if (open(header.path)) level(n.nodes, rest.slice(1), [...within, pill], header.path, open, out);
    } else {
      out.push(line({ type: "result", result: n }, rowKey(n.row)));
    }
  }
}

/** The rows of all results in display order; a result in several groups is
 * repeated. */
export function rows(results: Results): Row[] {
  const out: Row[] = [];
  const collect = (nodes: Node[]) => {
    for (const n of nodes) {
      if (n.type === "group") collect(n.nodes);
      else out.push(n.row);
    }
  };
  collect(results.nodes);
  return out;
}

/** Top-level groups, then distinct album rows and performances:
 * 3 albums, 6 performances. */
export function summary(results: Results, keys: GroupKey[]): Count[] {
  const all = rows(results);
  const distinct = (album: boolean) =>
    new Set(all.filter((r) => (r.type === "album") === album).map((r) => r.id)).size;
  const parts: Count[] = [];
  const key = keys[0];
  if (key !== undefined) {
    const n = results.nodes.filter((n) => n.type === "group" && n.by === key).length;
    parts.push({ n, what: key });
  }
  const albums = distinct(true);
  const performances = distinct(false);
  if (albums > 0) parts.push({ n: albums, what: keys.length === 0 ? "album" : "ungrouped album" });
  if (performances > 0 || parts.length === 0) parts.push({ n: performances, what: "performance" });
  return parts;
}

/** The number of distinct indirect albums and performances shown. */
export function indirectCount(results: Results): number {
  const lines = outline(results, [], () => true);
  return new Set(lines.filter(isIndirect).map(lineEntity)).size;
}
