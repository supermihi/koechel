// Names for the wire types generated from the OpenAPI spec (api.d.ts).
import type { components } from "./api.d.ts";

type S = components["schemas"];
export type AlbumDetail = S["AlbumDetail"];
export type AlbumRow = S["AlbumRow"];
export type ArtistRef = S["ArtistRef"];
export type Counts = S["Counts"];
export type Entity = S["Entity"];
export type Group = S["Group"];
export type GroupKey = S["GroupKey"];
export type Node = S["Node"];
export type OwnedCopy = S["OwnedCopy"];
export type PerformanceDetail = S["PerformanceDetail"];
export type PerformanceRecording = S["PerformanceRecording"];
export type PerformanceRow = S["PerformanceRow"];
export type Pill = S["Pill"];
export type Query = S["Query"];
export type ResultNode = S["ResultNode"];
export type Results = S["Results"];
export type Role = S["Role"];
export type Row = S["Row"];
export type Suggestion = S["Suggestion"];

// An object first, so that a key missing here does not type-check.
const KEYS = { album: true, work: true, composer: true, performer: true } satisfies Record<GroupKey, true>;
export const GROUP_KEYS = Object.keys(KEYS) as GroupKey[];

/** Whether a key's groups' keys are artists. */
export function isArtistKey(key: GroupKey): boolean {
  return key === "composer" || key === "performer";
}
