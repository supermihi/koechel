// The result tree as lines: headers, rows and dividers before the results
// without a key. A port of crates/api/src/outline.rs: a line says only what
// the pills and its enclosing headers do not (D48); sibling groups with the
// same contents share a header, and so does a chain of groups each with a
// single group inside. A single result that would say nothing beyond its
// length shares the header too: the line is the result's, headed by the groups.
import { composers, count, entityPill, names, performers, pillKey, sidePerformers } from "./display.ts";
import type { AlbumRow, ArtistRef, Entity, Group, GroupKey, Node, PerformanceRow, Pill, ResultNode, Results, Row } from "./types.ts";

export type Item =
  /** The results that follow at this level do not have this key. */
  | { type: "divider"; key: GroupKey }
  | { type: "group"; header: Header }
  | { type: "result"; result: ResultNode };

/** The header of one or more groups with the same contents: one step per
 * level, outermost first. */
export interface Header {
  steps: Step[];
}

/** Sibling groups with the same contents: one group, or several artists. */
export interface Step {
  by: GroupKey;
  groups: Group[];
}

export interface Line {
  item: Item;
  /** Identifies the line in the tree, also across queries. */
  path: string;
  /** The path of the enclosing header. */
  parent: string | null;
  /** The number of enclosing headers. */
  depth: number;
  /** The keys of the enclosing groups, the heading's included. */
  within: Entity[];
  /** For a result, the groups whose only content it is, shown in its place
   * when it would say nothing else. */
  heading: Header | null;
}

/** The innermost group: its nodes are the header's members. */
export function contents(h: Header): Group {
  return h.steps.at(-1)!.groups[0]!;
}

export function entities(h: Header): Entity[] {
  return h.steps.flatMap((s) => s.groups.map((g) => g.key));
}

/** The album it is a group of, if any: its details are the tracklist. */
export function headerAlbum(h: Header): AlbumRow | null {
  const a = entities(h).find((e) => e.type === "album");
  return a?.type === "album" ? a : null;
}

/** Kind and id of a line's entity, e.g. `performance:…`; for a header its
 * album, else its first key; null for dividers. Details are fetched by it. */
export function lineEntity(l: Line): string | null {
  switch (l.item.type) {
    case "divider":
      return null;
    case "group": {
      const a = headerAlbum(l.item.header);
      return a ? `album:${a.id}` : pillKey(entityPill(l.item.header.steps[0]!.groups[0]!.key));
    }
    case "result":
      return rowKey(l.item.result.row);
  }
}

/** Whether the line stands for the entity `kind:id`; a header stands for
 * all its keys, and so does a result for its heading's. */
export function lineIs(l: Line, entity: string): boolean {
  if (l.heading && entities(l.heading).some((e) => pillKey(entityPill(e)) === entity)) return true;
  switch (l.item.type) {
    case "divider":
      return false;
    case "group":
      return entities(l.item.header).some((e) => pillKey(entityPill(e)) === entity);
    case "result":
      return rowKey(l.item.result.row) === entity;
  }
}

export function isIndirect(l: Line): boolean {
  switch (l.item.type) {
    case "divider":
      return false;
    case "group":
      return l.item.header.steps.some((s) => s.groups.some((g) => g.indirect));
    case "result":
      return l.item.result.via.length > 0;
  }
}

/** Whether an enclosing group is of this kind. */
export function withinKind(l: Line, kind: Entity["type"]): boolean {
  return l.within.some((e) => e.type === kind);
}

/** What a line need not repeat: the pills and what its enclosing headers say. */
export class Known {
  /** Named alone: artist pills, artist keys. */
  #artists = new Set<string>();
  /** Named together: an album's artist credit, a work's composers. */
  #together: Set<string>[] = [];
  #albums = new Set<string>();
  /** Albums' years. */
  #years: number[] = [];
  /** Whether a work is. */
  #work = false;

  constructor(pills: Pill[], within: Entity[] = []) {
    for (const p of pills) if (p.kind === "artist") this.#artists.add(p.id);
    for (const e of within) this.push(e);
  }

  clone(): Known {
    const k = new Known([]);
    k.#artists = new Set(this.#artists);
    k.#together = [...this.#together];
    k.#albums = new Set(this.#albums);
    k.#years = [...this.#years];
    k.#work = this.#work;
    return k;
  }

  push(e: Entity) {
    switch (e.type) {
      case "artist":
        this.#artists.add(e.id);
        break;
      case "work":
        this.#work = true;
        this.#together.push(new Set(e.composers.map((a) => a.id)));
        break;
      case "album":
        this.#albums.add(e.id);
        if (e.year !== null) this.#years.push(e.year);
        this.#together.push(new Set(e.artists.map((a) => a.id)));
        break;
    }
  }

  /** `list` without the known artists, where `list` is part of `all`, the
   * artists named in the same place. Artists named together are known only
   * if they name exactly those of `all` they are among, so that an album
   * credited to a duo does not hide one of them on a solo track. */
  left(list: ArtistRef[], all: ArtistRef[]): ArtistRef[] {
    const part = new Set(list.map((a) => a.id));
    const whole = new Set(all.map((a) => a.id));
    const subset = (a: Set<string>, b: Set<string>) => [...a].every((x) => b.has(x));
    if (part.size > 0 && this.#together.some((t) => subset(part, t) && subset(t, whole))) return [];
    return list.filter((a) => !this.#artists.has(a.id));
  }

  /** An album's artist credit as far as it is not known: as printed if none
   * of it is, null if all of it is. */
  credit(a: AlbumRow): string | null {
    const left = this.left(a.artists, a.artists);
    if (left.length === a.artists.length) return a.artist || null;
    return left.length === 0 ? null : names(left, ", ");
  }

  /** Whether an enclosing header is this album. */
  album(id: string): boolean {
    return this.#albums.has(id);
  }

  /** A year unless an enclosing album has it. */
  year(y: number | null): number | null {
    return y !== null && this.#years.includes(y) ? null : y;
  }

  /** What a performance row shows. */
  credits(p: PerformanceRow): Credits {
    const c = composers(p);
    const m = performers(p);
    const all = [...c, ...m];
    const side = sidePerformers(p);
    return {
      // Under its work, the performers say which performance it is, even if
      // they are known and the row names nothing.
      title: !this.#work || m.length === 0,
      composers: this.left(c, all),
      performers: this.left(m, all),
      side: this.left(side, side).length,
      year: this.year(p.year),
    };
  }
}

/** What a performance row shows: the work's title and composers (`title`),
 * main performers, the number of side performers, the year. */
export interface Credits {
  title: boolean;
  composers: ArtistRef[];
  performers: ArtistRef[];
  side: number;
  year: number | null;
}

/** Whether a row would show only its length and side performers. */
export function saysNothing(c: Credits): boolean {
  return !c.title && c.composers.length === 0 && c.performers.length === 0 && c.year === null;
}

/** What the line need not repeat: `pills` and the enclosing groups. */
export function known(l: Line, pills: Pill[]): Known {
  return new Known(pills, l.within);
}

/** What its heading need not repeat: `known` without the heading. */
export function knownOutside(l: Line, pills: Pill[]): Known {
  const n = l.heading ? entities(l.heading).length : 0;
  return new Known(pills, l.within.slice(0, l.within.length - n));
}

/** A step of a header as shown: its keys' names, what tells them apart (a
 * work's composers, an album's credit) and an album's year, each without
 * what is known. */
export interface Shown {
  step: Step;
  name: string;
  by: string;
  year: number | null;
}

/** The steps that say something beyond `known`: a step is left out if all
 * its keys are known, unless it is the only one. */
export function shown(h: Header, k: Known): Shown[] {
  const known = k.clone();
  const out: Shown[] = [];
  const artistsOf = (s: Step) => s.groups.flatMap((g) => (g.key.type === "artist" ? [g.key] : []));
  for (const step of h.steps) {
    const key = step.groups[0]!.key;
    let name: string | null;
    if (step.by === "composer" || step.by === "performer") {
      const all = artistsOf(step);
      const left = known.left(all, all);
      name = left.length ? names(left, ", ") : null;
    } else {
      name = key.type === "artist" ? key.name : key.title;
    }
    if (name !== null) {
      const by =
        key.type === "work"
          ? names(known.left(key.composers, key.composers), ", ")
          : key.type === "album"
            ? (known.credit(key) ?? "")
            : "";
      const year = key.type === "album" ? known.year(key.year) : null;
      out.push({ step, name, by, year });
    }
    for (const g of step.groups) known.push(g.key);
  }
  if (out.length === 0) {
    const step = h.steps[0]!;
    out.push({ step, name: names(artistsOf(step), ", "), by: "", year: null });
  }
  return out;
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


/** The text of a divider. Pills are no performer keys, hence "other". */
export function dividerText(key: GroupKey, pills: Pill[]): string {
  // Every performance is on some album, but that may be hidden.
  if (key === "album") return "not on a matching album";
  const other = key === "performer" && pills.some((p) => p.kind === "artist");
  return `no ${other ? "other " : ""}${key}`;
}


/** What a header counts: its performances, for an album only if not all of
 * them match; null for complete albums. */
export function headerCount(h: Header): Count | null {
  const g = h.steps.flatMap((s) => s.groups).find((g) => g.key.type === "album") ?? contents(h);
  if (g.key.type !== "album") return { n: g.matches, what: "performance" };
  if (g.matches === 0 || g.matches >= g.key.performances) return null;
  return { n: g.matches, of: g.key.performances, what: "performance" };
}

/** The lines of the tree, as grouped by `keys` (those of the query), with the
 * contents of the headers whose path is `open`; `pills` are known. */
export function outline(results: Results, keys: GroupKey[], pills: Pill[], open: (path: string) => boolean): Line[] {
  const out: Line[] = [];
  level(results.nodes, keys, pills, [], null, open, out);
  return out;
}

function level(
  nodes: Node[],
  keys: GroupKey[],
  pills: Pill[],
  within: Entity[],
  parent: { path: string; depth: number } | null,
  open: (path: string) => boolean,
  out: Line[],
) {
  const line = (item: Item, id: string): Line => ({
    item,
    path: parent === null ? id : `${parent.path}/${id}`,
    parent: parent?.path ?? null,
    depth: parent === null ? 0 : parent.depth + 1,
    within,
    heading: null,
  });
  let rest = keys;
  for (const entry of merged(nodes)) {
    // A node that is no group by the level's key starts the keyless ones.
    while (rest.length > 0) {
      const key = rest[0]!;
      if (entry.type === "group" && entry.step.by === key) break;
      out.push(line({ type: "divider", key }, `no ${key}`));
      rest = rest.slice(1);
    }
    if (entry.type === "group") {
      let inner = rest.slice(1);
      const steps = [entry.step];
      // A group whose only member is a group shares its header.
      for (;;) {
        const entries = merged(steps.at(-1)!.groups[0]!.nodes);
        const only = entries[0];
        if (entries.length !== 1 || only?.type !== "group") break;
        inner = after(inner, only.step.by);
        steps.push(only.step);
      }
      const header: Header = { steps };
      const id = steps.map(stepId).join(" › ");
      const members = contents(header).nodes;
      const inside = [...within, ...entities(header)];
      const result = lone(members, pills, inside);
      if (result) {
        out.push({ ...line({ type: "result", result }, id), within: inside, heading: header });
        continue;
      }
      const l = line({ type: "group", header }, id);
      out.push(l);
      if (open(l.path)) level(members, inner, pills, inside, l, open, out);
    } else {
      out.push(line({ type: "result", result: entry.result }, rowKey(entry.result.row)));
    }
  }
}

/** The only result among `nodes` if, under `within`, its row would say
 * nothing but its length and side performers. Only direct ones: "via album"
 * is something to say. */
function lone(nodes: Node[], pills: Pill[], within: Entity[]): ResultNode | null {
  const only = nodes.length === 1 ? nodes[0]! : null;
  if (only?.type !== "result" || only.row.type !== "performance" || only.via.length > 0) return null;
  return saysNothing(new Known(pills, within).credits(only.row)) ? only : null;
}

/** `keys` after `key`, the key of a group among them. */
function after(keys: GroupKey[], key: GroupKey): GroupKey[] {
  const i = keys.indexOf(key);
  return i < 0 ? keys : keys.slice(i + 1);
}

/** "composer=artist:…+artist:…". */
function stepId(s: Step): string {
  return `${s.by}=${s.groups.map((g) => pillKey(entityPill(g.key))).join("+")}`;
}

type Entry = { type: "group"; step: Step } | { type: "result"; result: ResultNode };

/** The nodes of a level, with sibling artist groups of the same contents
 * merged into one step, where the first of them is. */
function merged(nodes: Node[]): Entry[] {
  const out: [Entry, string | null][] = [];
  for (const n of nodes) {
    if (n.type === "result") {
      out.push([{ type: "result", result: n }, null]);
    } else if (n.by === "composer" || n.by === "performer") {
      const rows = [...subtree(n.nodes)].sort().join(" ");
      const same = out.find(([e, r]) => e.type === "group" && e.step.by === n.by && r === rows);
      if (same?.[0].type === "group") same[0].step.groups.push(n);
      else out.push([{ type: "group", step: { by: n.by, groups: [n] } }, rows]);
    } else {
      out.push([{ type: "group", step: { by: n.by, groups: [n] } }, null]);
    }
  }
  return out.map(([e]) => e);
}

/** The results in a subtree, by `rowKey`. */
function subtree(nodes: Node[], out = new Set<string>()): Set<string> {
  for (const n of nodes) {
    if (n.type === "group") subtree(n.nodes, out);
    else out.add(rowKey(n.row));
  }
  return out;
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
  const lines = outline(results, [], [], () => true);
  return new Set(lines.filter(isIndirect).map(lineEntity)).size;
}
