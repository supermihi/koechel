import { deepStrictEqual as eq } from "node:assert/strict";
import { abbado, bpo, concerto, perf, pollini, schoenberg } from "./fixtures.ts";
import { duration, entityBy, parsePill, performerRole, performers, sidePerformers, title, trackRanges } from "./display.ts";

const ids = (l: { id: string }[]) => l.map((a) => a.id);

Deno.test("performers: credit order, no side performers, no credited composer", () => {
  eq(ids(performers(concerto)), [pollini.id, bpo.id, abbado.id]);
  eq(ids(sidePerformers(concerto)), ["a-guest"]);
});

Deno.test("performers: a composer who also performs is one", () => {
  const p = perf("p", [[schoenberg, "credited"], [schoenberg, "composer"], [schoenberg, "soloist"]]);
  eq(ids(performers(p)), [schoenberg.id]);
});

Deno.test("performerRole: the performing role, performer if only credited", () => {
  eq(performers(concerto).map((a) => performerRole(concerto, a)), ["soloist", "ensemble", "conductor"]);
  const p = perf("p", [[pollini, "credited"]]);
  eq(performerRole(p, pollini), "performer");
});

Deno.test("title leaves out composers that are pills", () => {
  eq(title(concerto, []), "Arnold Schönberg: Concerto");
  eq(title(concerto, [{ kind: "artist", id: schoenberg.id }]), "Concerto");
});

Deno.test("entityBy: work composers without pills, album artist", () => {
  const work = { type: "work" as const, id: "w", title: "W", composers: [schoenberg] };
  eq(entityBy(work, []), "Arnold Schönberg");
  eq(entityBy(work, [{ kind: "artist", id: schoenberg.id }]), "");
});

Deno.test("trackRanges joins consecutive tracks per disc", () => {
  const t = (disc: number, position: number) => ({ disc, position });
  eq(trackRanges({ album: { id: "a", title: "A" }, tracks: [t(5, 2), t(5, 3), t(5, 4), t(6, 1)] }), "5-2–4, 6-1");
});

Deno.test("duration", () => {
  eq(duration(245_000), "4:05");
  eq(duration(3_723_000), "1:02:03");
  eq(duration(null), "");
});

Deno.test("parsePill", () => {
  eq(parsePill("work:abc"), { kind: "work", id: "abc" });
  eq(parsePill("performance:abc"), null);
  eq(parsePill("artist:"), null);
});
