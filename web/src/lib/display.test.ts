import { deepStrictEqual as eq } from "node:assert/strict";
import { abbado, bpo, concerto, guest, rec, pollini, schoenberg } from "./fixtures.ts";
import { duration, entityBy, parsePill, performerIcon, performerLabel, performerRole, performers, sideNames, sidePerformers, sideText, title } from "./display.ts";
import type { RecordingRow } from "./types.ts";

const ids = (l: { id: string }[]) => l.map((a) => a.id);

Deno.test("performers: credit order, no side performers, no composer", () => {
  eq(ids(performers(concerto)), [pollini.id, bpo.id, abbado.id]);
  eq(ids(sidePerformers(concerto)), ["a-guest"]);
});

Deno.test("performers: a composer who also performs is one", () => {
  const p = rec("p", [[schoenberg, "soloist"], [schoenberg, "composer"]]);
  eq(ids(performers(p)), [schoenberg.id]);
});

Deno.test("performerRole: the performing role, else performer", () => {
  eq(performers(concerto).map((a) => performerRole(concerto, a)), ["soloist", "ensemble", "conductor"]);
  const p = rec("p", [[pollini, "performer"]]);
  eq(performerRole(p, pollini), "performer");
});

Deno.test("title leaves out composers that are pills", () => {
  eq(title(concerto, []), "Arnold Schönberg: Concerto");
  eq(title(concerto, [{ kind: "artist", id: schoenberg.id }]), "Concerto");
  eq(title({ ...concerto, composer_first: false }, []), "Concerto – Arnold Schönberg");
});

Deno.test("entityBy: work composers without pills, album artist", () => {
  const work = { type: "work" as const, id: "w", title: "W", composers: [schoenberg], composer_first: true };
  eq(entityBy(work, []), "Arnold Schönberg");
  eq(entityBy(work, [{ kind: "artist", id: schoenberg.id }]), "");
});

Deno.test("duration", () => {
  eq(duration(245_000), "4:05");
  eq(duration(3_723_000), "1:02:03");
  eq(duration(null), "");
});

Deno.test("parsePill", () => {
  eq(parsePill("work:abc"), { kind: "work", id: "abc" });
  eq(parsePill("recording:abc"), null);
  eq(parsePill("artist:"), null);
});

Deno.test("performers: a keyboard player has a keyboard, the label names the instrument", () => {
  eq(performers(concerto).map((a) => performerIcon(concerto, a)), ["keyboard", "ensemble", "conductor"]);
  eq(performerLabel(concerto, pollini), "soloist, piano");
  eq(performerLabel(concerto, abbado), "conductor");
  const duo = rec("d", [[pollini, "performer", ["piano", "violin"]]]);
  eq(performerIcon(duo, pollini), "artist");
});

Deno.test("side performers are named with their instruments", () => {
  eq(sideNames(concerto, [guest]), "A Guest (celesta, triangle)");
  eq(sideNames(concerto, [pollini]), "Maurizio Pollini");
});

Deno.test("sideText names as many as fit", () => {
  const side = ["A", "B", "C"].map((c) => c.repeat(20)).map((name) => ({ id: name, name }));
  const row = { credits: [] } as unknown as RecordingRow;
  const within = (width: number) => sideText(row, side, (s) => s.length <= width);
  const got = [within(69), within(59), within(38), within(3)];
  const [a, b, c] = side.map((s) => s.name);
  const want = [`with ${a}, ${b}, ${c}`, `with ${a}, ${b} and 1 other`, `with ${a} and 2 others`, "with 3 others"];
  if (got.join("|") !== want.join("|")) throw new Error(got.join("|"));
});
