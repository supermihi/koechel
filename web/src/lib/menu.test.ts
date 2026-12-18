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

Deno.test("a title is a recording that opens and adds its work", () => {
  const t = title({ ...concerto, work_id: "w1" });
  eq([t.kind, t.url, t.pill], ["recording", "https://musicbrainz.org/work/w1", { kind: "work", id: "w1" }]);
  eq(t.ref, { type: "recording", id: concerto.id, workId: "w1" });
});

Deno.test("a recording without a work opens its MB recording, if it has a single track", () => {
  const t = title(rec("s", [], { work_id: null, mb_recording_id: "r1" }));
  eq([t.url, t.pill], ["https://musicbrainz.org/recording/r1", null]);
  eq(title(rec("s", [], { work_id: null, mb_recording_id: null })).url, null);
});

Deno.test("a track opens its MB recording and cannot be added to the search", () => {
  const t = track({ title: "I. Allegro", length_ms: null, mb_recording_id: "r1", works: [{ id: "w2", title: "Concerto: I. Allegro" }] });
  eq([t.kind, t.url, t.pill], ["track", "https://musicbrainz.org/recording/r1", null]);
});
