import { deepStrictEqual as eq } from "node:assert/strict";
import { album, concerto, group, perf, pollini, result, schoenberg } from "./fixtures.ts";
import { countText, dividerText, groupCount, indirectCount, outline, summary } from "./outline.ts";
import type { Results } from "./types.ts";

const composer = { type: "artist" as const, ...schoenberg };
const other = perf("p2", [[pollini, "soloist"]]);

// Grouped by composer › work: one composer group, then a performance with
// neither key.
const tree: Results = {
  hidden: 0,
  nodes: [
    group("composer", composer, [
      group("work", { type: "work", id: "w1", title: "Concerto", composers: [schoenberg] }, [result(concerto)]),
    ]),
    result(other),
  ],
};

Deno.test("outline: closed groups, divider before keyless results", () => {
  const lines = outline(tree, ["composer", "work"], () => false);
  eq(lines.map((l) => l.path), [`composer=artist:${schoenberg.id}`, "no composer", "no work", "performance:p2"]);
});

Deno.test("outline: open groups nest, with paths, depth and enclosing keys", () => {
  const lines = outline(tree, ["composer", "work"], () => true);
  const c = `composer=artist:${schoenberg.id}`;
  eq(lines.map((l) => l.path), [c, `${c}/work=work:w1`, `${c}/work=work:w1/performance:p1`, "no composer", "no work", "performance:p2"]);
  eq(lines.map((l) => l.depth), [0, 1, 2, 0, 0, 0]);
  eq(lines[2]!.within, [{ kind: "artist", id: schoenberg.id }, { kind: "work", id: "w1" }]);
  eq(lines[2]!.parent, `${c}/work=work:w1`);
});

Deno.test("summary counts top-level groups and distinct rows", () => {
  const text = (r: Results, keys: Parameters<typeof summary>[1]) => summary(r, keys).map(countText).join(" · ");
  eq(text(tree, ["composer", "work"]), "1 composer · 2 performances");
  eq(text({ hidden: 0, nodes: [] }, []), "0 performances");
  const flat: Results = { hidden: 0, nodes: [{ type: "result", row: { type: "album", ...album("x", 3) }, via: [] }] };
  eq(text(flat, []), "1 album");
});

Deno.test("indirect results are counted once", () => {
  const r: Results = { hidden: 0, nodes: [result(concerto, ["x"]), group("work", { type: "work", id: "w", title: "W", composers: [] }, [result(concerto, ["x"])])] };
  eq(indirectCount(r), 1);
});

Deno.test("group notes and dividers", () => {
  const a = album("x", 5);
  const note = (g: Parameters<typeof groupCount>[0]) => {
    const c = groupCount(g);
    return c ? countText(c) : "";
  };
  eq(note({ by: "album", key: { type: "album", ...a }, indirect: false, matches: 2, nodes: [] }), "2 of 5 performances");
  eq(note({ by: "album", key: { type: "album", ...a }, indirect: false, matches: 5, nodes: [] }), "");
  eq(note({ by: "composer", key: composer, indirect: false, matches: 1, nodes: [] }), "1 performance");
  eq(dividerText("performer", [{ kind: "artist", id: "x" }]), "no other performer");
  eq(dividerText("album", []), "not on a matching album");
});
