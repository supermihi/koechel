import { deepStrictEqual as eq } from "node:assert/strict";
import { fromSearch, toQuery, toSearch } from "./selection.ts";

Deno.test("the selection survives the URL", () => {
  const s = { pills: [{ kind: "artist" as const, id: "a1" }, { kind: "work" as const, id: "w1" }], text: "op 3 & 4", grouping: ["composer" as const, "work" as const], sort: [{ level: "work" as const, by: "year" as const, descending: false }, { level: "recording" as const, by: "length" as const, descending: true }] };
  const search = toSearch(s);
  eq(search, "?pill=artist:a1&pill=work:w1&text=op+3+%26+4&group=composer,work&sort=work:year,recording:length:desc");
  eq(fromSearch(search), s);
});

Deno.test("empty and malformed parameters", () => {
  eq(toSearch({ pills: [], text: " ", grouping: [], sort: [] }), "");
  eq(fromSearch("?pill=nope&group=work,bogus,work&sort=work:year,work:name,recording:count,x:name"), {
    pills: [],
    text: "",
    grouping: ["work"],
    sort: [{ level: "work", by: "year", descending: false }],
  });
});

Deno.test("query text is trimmed, empty is null", () => {
  eq(toQuery({ pills: [], text: "  ", grouping: [], sort: [] }).text, null);
  eq(toQuery({ pills: [], text: " bach ", grouping: [], sort: [] }).text, "bach");
});
