import { deepStrictEqual as eq } from "node:assert/strict";
import { album, concerto, group, NO_COUNTS, rec, pollini, result, schoenberg } from "./fixtures.ts";
import { names } from "./display.ts";
import { countText, dividerText, headerCount, headerLength, Known, lineAlbums, lineEntity, lineIs, namedAlbums, outline, shown, summary, type Line } from "./outline.ts";
import type { ArtistRef, Counts, Group, RecordingRow } from "./types.ts";
import type { Results } from "./types.ts";

const composer = { type: "artist" as const, ...schoenberg };
const other = rec("p2", [[pollini, "soloist"]]);

// Grouped by composer › work: one composer group with a single work, so one
// header for both, then a recording with neither key.
const tree: Results = {
  counts: NO_COUNTS,
  nodes: [
    group("composer", composer, [
      group("work", { type: "work", id: "w1", title: "Concerto", composers: [schoenberg], composer_first: true }, [result(concerto)]),
    ]),
    result(other),
  ],
};

Deno.test("outline: closed groups, divider before keyless results", () => {
  const lines = outline(tree, ["composer", "work"], [], () => false);
  eq(lines.map((l) => l.path), [`composer=artist:${schoenberg.id} › work=work:w1`, "no composer", "no work", "recording:p2"]);
});

Deno.test("outline: open headers nest, with paths, depth and enclosing keys", () => {
  const lines = outline(tree, ["composer", "work"], [], () => true);
  const h = `composer=artist:${schoenberg.id} › work=work:w1`;
  eq(lines.map((l) => l.path), [h, `${h}/recording:p1`, "no composer", "no work", "recording:p2"]);
  eq(lines.map((l) => l.depth), [0, 1, 0, 0, 0]);
  eq(lines[1]!.within.map((e) => e.id), [schoenberg.id, "w1"]);
  eq(lines[1]!.parent, h);
});

Deno.test("summary: every kind of entity there is", () => {
  const text = (c: Partial<Counts>) => summary({ ...NO_COUNTS, ...c }).map(countText).join(" · ");
  eq(text({ albums: 1, recordings: 17, works: 17, composers: 3, performers: 1, indirect: 2 }), "1 album · 17 recordings · 17 works · 3 composers · 1 performer");
  eq(text({}), "0 recordings");
  eq(text({ albums: 1 }), "1 album");
});

Deno.test("outline: indirect results after direct ones follow a divider", () => {
  const lines = outline({ counts: NO_COUNTS, nodes: [result(concerto), result(other, ["x"])] }, [], [], () => true);
  eq(lines.map((l) => (l.item.type === "divider" ? l.item.key : l.item.type)), ["result", null, "result"]);
  const alone = outline({ counts: NO_COUNTS, nodes: [result(other, ["x"])] }, [], [], () => true);
  eq(alone.map((l) => l.item.type), ["result"]);
});

Deno.test("lineAlbums: what no header and no via names", () => {
  const on = (...titles: string[]) => rec("p9", [[pollini, "soloist"]], { owned_on: titles.map((t) => ({ id: t, title: t, cover: null })) });
  const a = { type: "album" as const, ...album("A", 5) };
  const albums = (nodes: Results["nodes"], keys: Parameters<typeof outline>[1], full = false) =>
    outline({ counts: NO_COUNTS, nodes }, keys, [], () => true).map((l) => lineAlbums(l, [], full)).find((x) => x !== null) ?? null;
  eq(albums([result(on("A"))], []), "on A");
  eq(albums([result(on("A"), ["A"])], []), null);
  eq(albums([group("album", a, [result(on("A")), result(on("A"))])], ["album"]), null);
  eq(albums([group("album", a, [result(on("A", "B", "C")), result(on("A"))])], ["album"]), "also on 2 albums");
  eq(albums([group("album", a, [result(on("A", "B", "C")), result(on("A"))])], ["album"], true), "also on B, C");
});

Deno.test("outline: an album without the album key follows a divider", () => {
  const a = { type: "album" as const, ...album("x", 5) };
  const lines = outline({ counts: NO_COUNTS, nodes: [group("composer", composer, [result(concerto)]), group("album", a, [result(concerto), result(other)])] }, ["composer"], [], () => true);
  eq(lines.map((l) => [l.item.type, l.depth]), [["group", 0], ["result", 1], ["divider", 0], ["group", 0], ["result", 1], ["result", 1]]);
});

Deno.test("group notes and dividers", () => {
  const a = album("x", 5);
  const note = (g: Group) => {
    const c = headerCount({ steps: [g] });
    return c ? countText(c) : "";
  };
  eq(note({ by: "album", keys: [{ type: "album", ...a }], indirect: false, matches: 2, length_ms: null, nodes: [] }), "2 of 5 recordings");
  eq(note({ by: "album", keys: [{ type: "album", ...a }], indirect: false, matches: 5, length_ms: null, nodes: [] }), "");
  eq(note({ by: "composer", keys: [composer], indirect: false, matches: 1, length_ms: null, nodes: [] }), "1 recording");
  eq(dividerText("performer", [{ kind: "artist", id: "x" }]), "no other performer");
  eq(dividerText("album", []), "not on a matching album");
});

Deno.test("a header's length is that of its matching recordings", () => {
  const a = { type: "album" as const, ...album("x", 5), length_ms: 3_600_000 };
  const g = (matches: number, length_ms: number | null): Group => ({ by: "album", keys: [a], indirect: false, matches, length_ms, nodes: [] });
  eq(headerLength({ steps: [{ by: "composer", keys: [composer], indirect: false, matches: 2, length_ms: 900_000, nodes: [] }, g(2, 600_000)] }), 600_000);
  eq(headerLength({ steps: [g(0, null)] }), 3_600_000);
});

// GROUP-LEAN: Maxwell's Silver Hammer on Abbey Road, by Lennon and McCartney.
const beatles: ArtistRef = { id: "a-beatles", name: "The Beatles" };
const lennon: ArtistRef = { id: "a-lennon", name: "John Lennon" };
const mccartney: ArtistRef = { id: "a-mccartney", name: "Paul McCartney" };
const maxwell = rec("p-maxwell", [[beatles, "performer"], [lennon, "composer"], [mccartney, "composer"]], { work: "Maxwell", year: 1969 });
const abbey = { type: "album" as const, ...album("abbey", 17), title: "Abbey Road", artist: "The Beatles", artists: [beatles], year: 1969 };
const maxwellWork = { type: "work" as const, id: "w-maxwell", title: "Maxwell", composers: [lennon, mccartney], composer_first: false };
/** A group of the composers, as the server merges them. */
const byComposers = (as: ArtistRef[], ...ps: RecordingRow[]) =>
  group("composer", as.map((a) => ({ type: "artist" as const, ...a })), (ps.length ? ps : [maxwell]).map((p) => result(p)));

Deno.test("a single child shares the header", () => {
  const twice = { ...maxwell, id: "p-twice" };
  const tree: Results = {
    counts: NO_COUNTS,
    nodes: [group("album", abbey, [group("work", maxwellWork, [byComposers([lennon, mccartney], maxwell, twice)])])],
  };
  const lines = outline(tree, ["album", "work", "composer"], [], () => true);
  eq(lines.length, 3);
  const h = lines[0]!.item;
  if (h.type !== "group") throw new Error("a header");
  eq(h.header.steps.map((g) => g.keys.length), [1, 1, 2]);
  eq(lines[1]!.depth, 1);
  eq(lines[1]!.parent, lines[0]!.path);
  const steps = shown(h.header, new Known([]));
  eq(steps.map((s) => s.name), ["Abbey Road", "Maxwell"]);
  eq(names(steps[1]!.composers, ", "), "John Lennon, Paul McCartney");
});

Deno.test("a lone row that would say nothing shares the header", () => {
  const martin: ArtistRef = { id: "a-martin", name: "George Martin" };
  const side = { ...maxwell, credits: [...maxwell.credits, { artist: martin, role: "side" as const, instruments: [] }] };
  const tree: Results = { counts: NO_COUNTS, nodes: [group("work", maxwellWork, [group("album", abbey, [byComposers([lennon, mccartney], side)])])] };
  const lines = outline(tree, ["work", "album", "composer"], [], () => true);
  eq(lines.length, 1);
  const l = lines[0]!;
  if (l.item.type !== "result" || l.heading === null) throw new Error("a row with a heading");
  eq(l.heading.steps.length, 3);
  eq(new Known([], l.within).credits(side).side, [martin]);
  eq(lineEntity(l), "recording:p-maxwell");
  eq(lineIs(l, "album:abbey"), true);
});

Deno.test("a lone row that says something stays", () => {
  // Under its work alone, the row names the Beatles.
  const tree: Results = { counts: NO_COUNTS, nodes: [group("work", maxwellWork, [result(maxwell)])] };
  const lines = outline(tree, ["work"], [], () => true);
  eq(lines.length, 2);
  eq(lines[1]!.heading, null);
});

Deno.test("a row does not repeat its album's credit and year", () => {
  const known = new Known([], [abbey]);
  const c = known.credits(maxwell);
  eq([c.performers, c.year], [[], null]);
  eq(names(c.composers, ", "), "John Lennon, Paul McCartney");
});

Deno.test("a duo album does not hide a solo performer", () => {
  const freire: ArtistRef = { id: "a-freire", name: "Nelson Freire" };
  const duo = { type: "album" as const, ...album("duo", 2), artists: [pollini, freire] };
  const solo = rec("s", [[pollini, "soloist"], [schoenberg, "composer"]]);
  const known = new Known([], [duo]);
  eq(names(known.credits(solo).performers, ""), pollini.name);
  eq(known.credits(rec("d", [[pollini, "soloist"], [freire, "soloist"]])).performers, []);
});

Deno.test("a row names the albums that no enclosing header is, in the row's order", () => {
  const on = ["early", "kaiser", "late"].map((id) => ({ id, title: id, cover: null }));
  const p = rec("r", [[pollini, "soloist"]], { owned_on: on });
  const ids = (l: Line) => namedAlbums(l, []).map((a) => a.id);
  const line = (within: Line["within"]): Line => ({
    item: { type: "result", result: { row: p, via: [] } },
    path: "r",
    parent: null,
    depth: 0,
    within,
    heading: null,
  });
  eq(ids(line([])), ["early", "kaiser", "late"]);
  eq(ids(line([{ type: "album", ...album("kaiser", 1) }])), ["early", "late"]);
});
