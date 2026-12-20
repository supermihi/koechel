import { deepStrictEqual as eq } from "node:assert/strict";
import { base, left, nextStep, parseView, parts, rough, roughLength, share, size, START, type Stand, tabOf, trail, type View, viewHash } from "./ingest.ts";
import type { ProgressCounts } from "./types.ts";

const a = (files: number) => ({ files, duration_ms: files * 1000, bytes: files * 10 });

const counts: ProgressCounts = {
  all: a(13),
  approved: a(2),
  matched: a(1),
  candidates: [{ strength: "ambiguous", amount: a(3) }, { strength: "unique", amount: a(2) }],
  unproposed: a(2),
  parked: a(2),
  unreadable: a(1),
};

Deno.test("parts: the collection's, strengths in order, then the rest; they add up", () => {
  const p = parts(counts);
  eq(p.map((x) => x.key), ["approved", "matched", "unique", "ambiguous", "unproposed", "parked", "unreadable"]);
  eq(p.map((x) => x.amount.files), [2, 1, 2, 3, 2, 2, 1]);
  eq(p.reduce((s, x) => s + x.amount.files, 0), counts.all.files);
  eq(left(counts), 9);
});

Deno.test("size: decimal units, three significant digits", () => {
  eq([size(0), size(999), size(1000), size(12_345), size(123_456_789), size(1_210_000_000)], ["0 B", "999 B", "1.00 KB", "12.3 KB", "123 MB", "1.21 GB"]);
  eq([size(1_210_000_000, 2), size(12_345, 2), size(123_456_789, 2)], ["1.2 GB", "12 KB", "123 MB"]);
});

Deno.test("rough amounts: lengths in minutes, hours or days; shares", () => {
  const h = 3_600_000;
  eq([roughLength(40 * 60_000), roughLength(7.4 * h), roughLength(50 * h), roughLength((1192 * 60 + 31) * 60_000)], ["40 min", "7 h", "50 h", "50 days"]);
  eq([rough(a(1234), "files"), rough({ files: 1, duration_ms: 3 * h, bytes: 1_234_000_000 }, "size")], ["1,234", "1.2 GB"]);
  eq([share(0, 10), share(1, 1000), share(1, 3), share(5, 0)], ["–", "<1%", "33%", "–"]);
});

Deno.test("paths: base name and trail from the root", () => {
  eq(base("/music/Klassik/Bach/"), "Bach");
  eq(trail(["/music", "/music2"], "/music/Klassik/Bach"), ["/music", "/music/Klassik", "/music/Klassik/Bach"]);
  eq(trail(["/music"], "/music"), ["/music"]);
  eq(trail(["/music"], "/elsewhere"), ["/elsewhere"]);
});

Deno.test("view: round trip through the fragment", () => {
  eq(parseView("#results"), null);
  eq(parseView("#files"), START);
  const v: View = { tab: "review", dir: "/music/a b&c", by: "length", strengths: ["unique", "ambiguous"], candidate: 7 };
  eq(parseView(viewHash(v)), v);
  eq(parseView(viewHash({ ...v, candidate: null })), { ...v, candidate: null });
  eq(viewHash(START), "#files");
  eq(parseView("#files?strength=ambiguous,nope&tab=nope&by=weight"), { ...START, strengths: ["ambiguous"] });
  eq(parseView("#files?tab=database&candidate=3"), { ...START, tab: "review", candidate: 3 });
});

Deno.test("next step: scan, match, review, fetch, project, in that order", () => {
  const done: Stand = { roots: 1, files: 10, outdated: false, candidateFiles: 0, matched: 0, approved: 3, fetched: 3, fetchedSinceProject: false };
  eq(nextStep({ ...done, roots: 0, files: 0 }), null);
  eq(nextStep({ ...done, files: 0 }), "scan");
  eq(nextStep({ ...done, outdated: true, candidateFiles: 4 }), "match");
  eq(nextStep({ ...done, candidateFiles: 4, approved: 5 }), "review");
  eq(nextStep({ ...done, matched: 1 }), "review");
  eq(nextStep({ ...done, approved: 4 }), "fetch");
  eq(nextStep({ ...done, approved: 4, fetched: null }), null);
  eq(nextStep({ ...done, fetchedSinceProject: true }), "project");
  eq(nextStep(done), null);
});

Deno.test("tabs: scan and match are on files, fetch and project on the database", () => {
  eq((["scan", "match", "review", "fetch", "project"] as const).map(tabOf), ["files", "files", "review", "database", "database"]);
});
