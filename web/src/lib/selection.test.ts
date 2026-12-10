import { deepStrictEqual as eq } from "node:assert/strict";
import { fromSearch, toQuery, toSearch } from "./selection.ts";

Deno.test("the selection survives the URL", () => {
  const s = { pills: [{ kind: "artist" as const, id: "a1" }, { kind: "work" as const, id: "w1" }], text: "op 3 & 4", grouping: ["composer" as const, "work" as const], hideIndirect: true };
  const search = toSearch(s);
  eq(search, "?pill=artist:a1&pill=work:w1&text=op+3+%26+4&group=composer,work&hide-indirect");
  eq(fromSearch(search), s);
});

Deno.test("empty and malformed parameters", () => {
  eq(toSearch({ pills: [], text: " ", grouping: [], hideIndirect: false }), "");
  eq(fromSearch("?pill=nope&group=work,bogus,work"), { pills: [], text: "", grouping: ["work"], hideIndirect: false });
});

Deno.test("query text is trimmed, empty is null", () => {
  eq(toQuery({ pills: [], text: "  ", grouping: [], hideIndirect: false }).text, null);
  eq(toQuery({ pills: [], text: " bach ", grouping: [], hideIndirect: false }).text, "bach");
});
