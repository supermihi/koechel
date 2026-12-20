import { deepStrictEqual as eq } from "node:assert/strict";
import { base, left, nextStep, parseView, parts, size, START, type Stand, tabOf, trail, type View, viewHash } from "./ingest.ts";
import type { ProgressCounts } from "./types.ts";

const a = (files: number) => ({ files, duration_ms: files * 1000, bytes: files * 10 });

const counts: ProgressCounts = {
  all: a(13),
  approved: a(2),
  matched: a(1),
  candidates: [{ tier: "B", amount: a(3) }, { tier: "A", amount: a(2) }, { tier: "C", amount: a(0) }, { tier: "D", amount: a(0) }],
  unproposed: a(2),
  parked: a(2),
  unreadable: a(1),
};

Deno.test("parts: the collection's, tiers in order, then the rest; they add up", () => {
  const p = parts(counts);
  eq(p.map((x) => x.key), ["approved", "matched", "A", "B", "C", "D", "unproposed", "parked", "unreadable"]);
  eq(p.map((x) => x.amount.files), [2, 1, 2, 3, 0, 0, 2, 2, 1]);
  eq(p.reduce((s, x) => s + x.amount.files, 0), counts.all.files);
  eq(left(counts), 9);
});

Deno.test("size: decimal units, three significant digits", () => {
  eq([size(0), size(999), size(1000), size(12_345), size(123_456_789), size(1_210_000_000)], ["0 B", "999 B", "1.00 KB", "12.3 KB", "123 MB", "1.21 GB"]);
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
  const v: View = { tab: "review", dir: "/music/a b&c", tiers: ["A", "C"], candidate: 7 };
  eq(parseView(viewHash(v)), v);
  eq(parseView(viewHash({ ...v, candidate: null })), { ...v, candidate: null });
  eq(viewHash(START), "#files");
  eq(parseView("#files?tier=AX&tab=nope"), { ...START, tiers: ["A"] });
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
