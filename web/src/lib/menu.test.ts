import { concerto, rec, schoenberg } from "./fixtures.ts";
import { artist, title, track } from "./menu.ts";

function eq(actual: unknown, expected: unknown) {
  const [a, e] = [JSON.stringify(actual), JSON.stringify(expected)];
  if (a !== e) throw new Error(`expected ${e}, got ${a}`);
}

Deno.test("an artist opens in MusicBrainz and can be a pill", () => {
  const t = artist(schoenberg);
  eq(t.url, "https://musicbrainz.org/artist/a-schoenberg");
  eq(t.pill, { kind: "artist", id: "a-schoenberg" });
});

Deno.test("a title is its work, and its MB recording if it has one track", () => {
  eq(title({ ...concerto, work_id: "w1" }).map((t) => t.url), ["https://musicbrainz.org/work/w1"]);
  eq(title(rec("s", [], { work_id: "w1", mb_recording_id: "r1" })).map((t) => t.kind), ["work", "recording"]);
  eq(title(rec("s", [], { work_id: null, mb_recording_id: "r1" })).map((t) => t.kind), ["recording"]);
});

Deno.test("a track and its works cannot be added to the search", () => {
  const targets = track({ title: "I. Allegro", length_ms: null, mb_recording_id: "r1", works: [{ id: "w2", title: "Concerto: I. Allegro" }] });
  eq(targets.map((t) => [t.kind, t.pill]), [["recording", null], ["work", null]]);
});
