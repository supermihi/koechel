// Names for the wire types generated from the OpenAPI spec (api.d.ts).
import type { components } from "./api.d.ts";

type S = components["schemas"];
export type AlbumDetail = S["AlbumDetail"];
export type AlbumRef = S["AlbumRef"];
export type AlbumRow = S["AlbumRow"];
export type ArtistDetail = S["ArtistDetail"];
export type ArtistRef = S["ArtistRef"];
export type Credit = S["Credit"];
export type Counts = S["Counts"];
export type Entity = S["Entity"];
export type Group = S["Group"];
export type GroupKey = S["GroupKey"];
export type Node = S["Node"];
export type RecordingDetail = S["RecordingDetail"];
export type RecordingTrack = S["RecordingTrack"];
export type RecordingRow = S["RecordingRow"];
export type Pill = S["Pill"];
export type Query = S["Query"];
export type ResultNode = S["ResultNode"];
export type Results = S["Results"];
export type WorkDetail = S["WorkDetail"];
export type Role = S["Role"];
export type Suggestion = S["Suggestion"];

// The rules on the wire enums below are objects with a field for each
// variant (`satisfies Record<…>`), so that a variant added to the spec does
// not type-check until it is given its rule here.

/** Whether a key's groups' keys are artists. */
const ARTIST_KEY = { album: false, work: false, composer: true, performer: true } as const satisfies Record<GroupKey, boolean>;
export const GROUP_KEYS = Object.keys(ARTIST_KEY) as GroupKey[];

export function isArtistKey(key: GroupKey): boolean {
  return ARTIST_KEY[key];
}

/** Whether a role is one of those who perform. */
const PERFORMING = {
  composer: false,
  lyricist: false,
  conductor: true,
  ensemble: true,
  soloist: true,
  performer: true,
  side: false,
} as const satisfies Record<Role, boolean>;
export type PerformingRole = { [R in Role]: (typeof PERFORMING)[R] extends true ? R : never }[Role];

export function isPerforming(role: Role): role is PerformingRole {
  return PERFORMING[role];
}

export type PillKind = Pill["kind"];
const PILL_KINDS = { artist: true, work: true, album: true } satisfies Record<PillKind, true>;

export function isPillKind(s: string): s is PillKind {
  return Object.hasOwn(PILL_KINDS, s);
}
