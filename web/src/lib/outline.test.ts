import { deepStrictEqual as eq } from "node:assert/strict";
import { album, concerto, group, NO_COUNTS, perf, pollini, result, schoenberg } from "./fixtures.ts";
import { names } from "./display.ts";
import { countText, dividerText, headerCount, Known, lineEntity, lineIs, outline, shown, summary } from "./outline.ts";
import type { ArtistRef, Counts, Group, PerformanceRow } from "./types.ts";
import type { Results } from "./types.ts";

const composer = { type: "artist" as const, ...schoenberg };
const other = perf("p2", [[pollini, "soloist"]]);

// Grouped by composer › work: one composer group with a single work, so one
// header for both, then a performance with neither key.
const tree: Results = {
  counts: NO_COUNTS,
  nodes: [
    group("composer", composer, [
      group("work", { type: "work", id: "w1", title: "Concerto", composers: [schoenberg] }, [result(concerto)]),
    ]),
    result(other),
  ],
};

Deno.test("outline: closed groups, divider before keyless results", () => {
  const lines = outline(tree, ["composer", "work"], [], () => false);
  eq(lines.map((l) => l.path), [`composer=artist:${schoenberg.id} › work=work:w1`, "no composer", "no work", "performance:p2"]);
});

Deno.test("outline: open headers nest, with paths, depth and enclosing keys", () => {
  const lines = outline(tree, ["composer", "work"], [], () => true);
  const h = `composer=artist:${schoenberg.id} › work=work:w1`;
  eq(lines.map((l) => l.path), [h, `${h}/performance:p1`, "no composer", "no work", "performance:p2"]);
  eq(lines.map((l) => l.depth), [0, 1, 0, 0, 0]);
  eq(lines[1]!.within.map((e) => e.id), [schoenberg.id, "w1"]);
  eq(lines[1]!.parent, h);
});

Deno.test("summary: top-level groups, then what is not grouped", () => {
  const text = (c: Partial<Counts>, keys: Parameters<typeof summary>[1]) => summary({ ...NO_COUNTS, ...c }, keys).map(countText).join(" · ");
  eq(text({ groups: 1, performances: 2 }, ["composer", "work"]), "1 composer · 2 performances");
  eq(text({}, []), "0 performances");
  eq(text({ albums: 1 }, []), "1 album");
  eq(text({ groups: 2, albums: 1 }, ["work"]), "2 works · 1 ungrouped album");
});

Deno.test("group notes and dividers", () => {
  const a = album("x", 5);
  const note = (g: Group) => {
    const c = headerCount({ steps: [g] });
    return c ? countText(c) : "";
  };
  eq(note({ by: "album", keys: [{ type: "album", ...a }], indirect: false, matches: 2, nodes: [] }), "2 of 5 performances");
  eq(note({ by: "album", keys: [{ type: "album", ...a }], indirect: false, matches: 5, nodes: [] }), "");
  eq(note({ by: "composer", keys: [composer], indirect: false, matches: 1, nodes: [] }), "1 performance");
  eq(dividerText("performer", [{ kind: "artist", id: "x" }]), "no other performer");
  eq(dividerText("album", []), "not on a matching album");
});

// GROUP-LEAN: Maxwell's Silver Hammer on Abbey Road, by Lennon and McCartney.
const beatles: ArtistRef = { id: "a-beatles", name: "The Beatles" };
const lennon: ArtistRef = { id: "a-lennon", name: "John Lennon" };
const mccartney: ArtistRef = { id: "a-mccartney", name: "Paul McCartney" };
const maxwell = perf("p-maxwell", [[beatles, "performer"], [lennon, "composer"], [mccartney, "composer"]], { work: "Maxwell", year: 1969 });
const abbey = { type: "album" as const, ...album("abbey", 17), title: "Abbey Road", artist: "The Beatles", artists: [beatles], year: 1969 };
const maxwellWork = { type: "work" as const, id: "w-maxwell", title: "Maxwell", composers: [lennon, mccartney] };
/** A group of the composers, as the server merges them. */
const byComposers = (as: ArtistRef[], ...ps: PerformanceRow[]) =>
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
  eq(steps[1]!.by, "John Lennon, Paul McCartney");
});

Deno.test("a lone row that would say nothing shares the header", () => {
  const martin: ArtistRef = { id: "a-martin", name: "George Martin" };
  const side = { ...maxwell, credits: [...maxwell.credits, { artist: martin, role: "side" as const }] };
  const tree: Results = { counts: NO_COUNTS, nodes: [group("work", maxwellWork, [group("album", abbey, [byComposers([lennon, mccartney], side)])])] };
  const lines = outline(tree, ["work", "album", "composer"], [], () => true);
  eq(lines.length, 1);
  const l = lines[0]!;
  if (l.item.type !== "result" || l.heading === null) throw new Error("a row with a heading");
  eq(l.heading.steps.length, 3);
  eq(new Known([], l.within).credits(side).side, 1);
  eq(lineEntity(l), "performance:p-maxwell");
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
  const solo = perf("s", [[pollini, "soloist"], [schoenberg, "composer"]]);
  const known = new Known([], [duo]);
  eq(names(known.credits(solo).performers, ""), pollini.name);
  eq(known.credits(perf("d", [[pollini, "soloist"], [freire, "soloist"]])).performers, []);
});
