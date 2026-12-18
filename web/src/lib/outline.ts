// The result tree as lines: headers, recording rows, dividers before the
// results without a key and before the indirect results that follow direct
// ones (which look no weaker). A line leaves out what the pills and its enclosing headers
// say (D46). A group whose only member is a group shares its header with it,
// and so does a single result that would say nothing beyond its length: the
// line is the result's, headed by the groups.
import { composers, count, entityPill, names, performers, pillKey, sidePerformers } from "./display.ts";
import { isArtistKey } from "./types.ts";
import type { AlbumRef, AlbumRow, ArtistRef, Counts, Entity, Group, GroupKey, Node, RecordingRow, Pill, ResultNode, Results } from "./types.ts";

export type Item =
  /** The results that follow at this level do not have this key; null:
   * they are indirect, the ones before are not. */
  | { type: "divider"; key: GroupKey | null }
  | { type: "group"; header: Header }
  | { type: "result"; result: ResultNode };

/** The header of a group, or of a chain of groups each the only member of
 * the one before: one step per group, outermost first. */
export interface Header {
  steps: Group[];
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
  return h.steps.at(-1)!;
}

export function entities(h: Header): Entity[] {
  return h.steps.flatMap((g) => g.keys);
}

/** The album it is a group of, if any. */
export function headerAlbum(h: Header): AlbumRow | null {
  const a = entities(h).find((e) => e.type === "album");
  return a?.type === "album" ? a : null;
}

/** Kind and id of a line's entity, e.g. `recording:…`; for a header its
 * album, else its first key; null for dividers. A recording's details are
 * fetched by it. */
export function lineEntity(l: Line): string | null {
  switch (l.item.type) {
    case "divider":
      return null;
    case "group": {
      const a = headerAlbum(l.item.header);
      return a ? `album:${a.id}` : pillKey(entityPill(l.item.header.steps[0]!.keys[0]!));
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
      return l.item.header.steps.some((g) => g.indirect);
    case "result":
      return l.item.result.via.length > 0;
  }
}

/** Its recording, if it is a result. */
export function lineRecording(l: Line): RecordingRow | null {
  return l.item.type === "result" ? l.item.result.row : null;
}

/** The recording whose track list the line can show: only one whose tracks
 * say more than its line, several or a part of its work (D53). */
export function lineTracklist(l: Line): RecordingRow | null {
  const p = lineRecording(l);
  return p && p.tracks > 0 ? p : null;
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

  /** What a recording row shows. */
  credits(p: RecordingRow): Credits {
    const c = composers(p);
    const m = performers(p);
    const all = [...c, ...m];
    const side = sidePerformers(p);
    return {
      // Under its work, the performers say which recording it is, even if
      // they are known and the row names nothing.
      title: !this.#work || m.length === 0,
      composers: this.left(c, all),
      performers: this.left(m, all),
      side: this.left(side, side),
      year: this.year(p.year),
    };
  }
}

/** What a recording row shows: the work's title and composers (`title`),
 * main performers, side performers (D32: by default only their number), the
 * year. */
export interface Credits {
  title: boolean;
  composers: ArtistRef[];
  performers: ArtistRef[];
  side: ArtistRef[];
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

/** A step of a header as shown: its keys' names, what tells them apart and
 * an album's year, each without what is known. A work's composers go around
 * its title as on a row, so that grouping by work lifts the row's first line
 * into the header unchanged. */
export interface Shown {
  step: Group;
  composers: ArtistRef[];
  composerFirst: boolean;
  /** The artists `name` names, if the step is one of artists. */
  artists: ArtistRef[];
  name: string;
  by: string;
  year: number | null;
}

/** The steps that say something beyond `known`: a step is left out if all
 * its keys are known, unless it is the only one. */
export function shown(h: Header, k: Known): Shown[] {
  const known = k.clone();
  const out: Shown[] = [];
  const artistsOf = (g: Group) => g.keys.flatMap((k) => (k.type === "artist" ? [k] : []));
  for (const step of h.steps) {
    const key = step.keys[0]!;
    let name: string | null;
    if (isArtistKey(step.by)) {
      const all = artistsOf(step);
      const left = known.left(all, all);
      name = left.length ? names(left, ", ") : null;
    } else {
      name = key.type === "artist" ? key.name : key.title;
    }
    if (name !== null) {
      const composers = key.type === "work" ? known.left(key.composers, key.composers) : [];
      const artists = key.type === "artist" ? known.left(artistsOf(step), artistsOf(step)) : [];
      const by = key.type === "album" ? (known.credit(key) ?? "") : "";
      const year = key.type === "album" ? known.year(key.year) : null;
      const composerFirst = key.type === "work" && key.composer_first;
      out.push({ step, composers, composerFirst, artists, name, by, year });
    }
    for (const k of step.keys) known.push(k);
  }
  if (out.length === 0) {
    const step = h.steps[0]!;
    out.push({ step, composers: [], composerFirst: false, artists: artistsOf(step), name: names(artistsOf(step), ", "), by: "", year: null });
  }
  return out;
}

/** "via album …", for results that are indirect by an album's title. */
export function via(l: Line): string | null {
  if (l.item.type !== "result" || l.item.result.via.length === 0) return null;
  return `via album ${l.item.result.via.map((a) => a.title).join(", ")}`;
}

/** The albums a recording's line names, which are those whose covers it
 * shows (D55): the ones it is on that no enclosing header is, earliest
 * first. */
export function namedAlbums(l: Line, pills: Pill[]): AlbumRef[] {
  if (l.item.type !== "result") return [];
  const k = known(l, pills);
  return l.item.result.row.owned_on.filter((a) => !k.album(a.id));
}

/** What a recording's line says about the albums it is on, beyond those
 * that an enclosing header or "via album" names (D53): "on Abbey Road",
 * "also on 2 albums"; with `full` (on selection or hover), each by title.
 * null if there is nothing to say. */
export function lineAlbums(l: Line, pills: Pill[], full: boolean): string | null {
  if (l.item.type !== "result") return null;
  const r = l.item.result;
  const k = known(l, pills);
  const others = r.row.owned_on.filter((a) => !k.album(a.id) && !r.via.some((v) => v.id === a.id)).map((a) => a.title);
  const also = others.length < r.row.owned_on.length ? "also " : "";
  if (others.length === 0) return null;
  if (others.length === 1 || full) return `${also}on ${others.join(", ")}`;
  return `${also}on ${count(others.length, "album")}`;
}

export function rowKey(row: RecordingRow): string {
  return `recording:${row.id}`;
}

/** What is counted: the entities of group keys, or recordings. Clients show
 * it as a word or an icon. */
export type Counted = GroupKey | "recording";

/** A number of things, `of` a total if only some match. */
export interface Count {
  n: number;
  of?: number;
  what: Counted;
}

/** "3 recordings", "2 of 5 recordings". */
export function countText(c: Count): string {
  return c.of === undefined ? count(c.n, c.what) : `${c.n} of ${count(c.of, c.what)}`;
}


/** Whether a node is indirect: an indirect album, a borrowing recording, or
 * a group of nothing else. These rank last on their level. */
function indirect(node: Node): boolean {
  if (node.type === "result") return node.via.length > 0;
  return node.indirect || (node.nodes.length > 0 && node.nodes.every(indirect));
}

/** The text of a divider. Pills are no performer keys, hence "other". */
export function dividerText(key: GroupKey | null, pills: Pill[]): string {
  if (key === null) return "indirect results";
  // Every recording is on some album, but with an album pill only that one
  // is a key.
  if (key === "album") return "not on a matching album";
  const other = key === "performer" && pills.some((p) => p.kind === "artist");
  return `no ${other ? "other " : ""}${key}`;
}


/** What a header counts: its recordings, for an album only if not all of
 * them match; null for complete albums. */
export function headerCount(h: Header): Count | null {
  const g = h.steps.find((g) => g.keys[0]!.type === "album") ?? contents(h);
  const key = g.keys[0]!;
  if (key.type !== "album") return { n: g.matches, what: "recording" };
  if (g.matches === 0 || g.matches >= key.recordings) return null;
  return { n: g.matches, of: key.recordings, what: "recording" };
}

/** The total length of the recordings a header counts, as far as it is
 * known; an album's whole length if none of its recordings matches. */
export function headerLength(h: Header): number | null {
  const g = h.steps.find((g) => g.keys[0]!.type === "album") ?? contents(h);
  const key = g.keys[0]!;
  return key.type === "album" && g.matches === 0 ? key.length_ms : g.length_ms;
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
  // Within the results with and without a key: whether there were direct
  // ones, and whether the indirect ones were set apart.
  let direct = false;
  let apart = false;
  for (const node of nodes) {
    // A node that is no group by the level's key starts the keyless ones.
    while (rest.length > 0) {
      const key = rest[0]!;
      if (node.type === "group" && node.by === key) break;
      out.push(line({ type: "divider", key }, `no ${key}`));
      rest = rest.slice(1);
      direct = apart = false;
    }
    if (!indirect(node)) direct = true;
    else if (direct && !apart) {
      out.push(line({ type: "divider", key: null }, `indirect ${rest.length}`));
      apart = true;
    }
    if (node.type === "group") {
      let inner = rest.slice(1);
      const steps: Group[] = [node];
      // A group whose only member is a group shares its header.
      for (;;) {
        const members = steps.at(-1)!.nodes;
        const only = members[0];
        if (members.length !== 1 || only?.type !== "group") break;
        inner = after(inner, only.by);
        steps.push(only);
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
      out.push(line({ type: "result", result: node }, rowKey(node.row)));
    }
  }
}

/** The only result among `nodes` if, under `within`, its row would say
 * nothing but its length and side performers. Only direct ones: "via album"
 * is something to say. */
function lone(nodes: Node[], pills: Pill[], within: Entity[]): ResultNode | null {
  const only = nodes.length === 1 ? nodes[0]! : null;
  if (only?.type !== "result" || only.via.length > 0) return null;
  return saysNothing(new Known(pills, within).credits(only.row)) ? only : null;
}

/** `keys` after `key`, the key of a group among them. */
function after(keys: GroupKey[], key: GroupKey): GroupKey[] {
  const i = keys.indexOf(key);
  return i < 0 ? keys : keys.slice(i + 1);
}

/** "composer=artist:…+artist:…". */
function stepId(g: Group): string {
  return `${g.by}=${g.keys.map((k) => pillKey(entityPill(k))).join("+")}`;
}

/** What the results hold (D53), without what there is none of: 1 album,
 * 17 recordings, 17 works, 3 composers, 1 performer. Indirect results are
 * counted separately. */
export function summary(c: Counts): Count[] {
  const parts: Count[] = [
    { n: c.albums, what: "album" },
    { n: c.recordings, what: "recording" },
    { n: c.works, what: "work" },
    { n: c.composers, what: "composer" },
    { n: c.performers, what: "performer" },
  ];
  const shown = parts.filter((p) => p.n > 0);
  return shown.length > 0 ? shown : [{ n: 0, what: "recording" }];
}
