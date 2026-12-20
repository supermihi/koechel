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
export type Sort = S["Sort"];
export type SortField = S["SortField"];
export type SortLevel = S["SortLevel"];
export type Suggestion = S["Suggestion"];

// The rules on the wire enums below are objects with a field for each
// variant (`satisfies Record<…>`), so that a variant added to the spec does
// not type-check until it is given its rule here.

/** Whether a key's groups' keys are artists. In the grouping switch's
 * initial order, which a key turned on keeps: a composer before their works,
 * and the album, which cuts across the others, last. */
const ARTIST_KEY = { composer: true, work: false, performer: true, album: false } as const satisfies Record<GroupKey, boolean>;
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

/** The fields a level can be ordered by, with their labels there; the
 * first is its default. */
const SORT_FIELDS = {
  composer: { name: "name", year: "earliest recording", length: "total length", count: "recordings" },
  performer: { name: "name", year: "earliest recording", length: "total length", count: "recordings" },
  work: { name: "name", year: "earliest recording", length: "total length", count: "recordings" },
  album: { artist: "artist", name: "title", year: "year", length: "total length", count: "recordings" },
  recording: { track: "track order", name: "name", year: "year", length: "length" },
} as const satisfies Record<SortLevel, Partial<Record<SortField, string>>>;

export function sortFields(level: SortLevel): [SortField, string][] {
  return Object.entries(SORT_FIELDS[level]) as [SortField, string][];
}

export function defaultSortField(level: SortLevel): SortField {
  return sortFields(level)[0]![0];
}

export function sortLevels(): SortLevel[] {
  return Object.keys(SORT_FIELDS) as SortLevel[];
}

// Ingestion (INGEST-DASH).
export type Amount = S["Amount"];
export type CandidateEdition = S["CandidateEdition"];
export type CandidateDetail = S["CandidateDetail"];
export type CandidateList = S["CandidateList"];
export type CandidateSummary = S["CandidateSummary"];
export type CollectionRelease = S["CollectionRelease"];
export type AddStatus = S["AddStatus"];
export type UpdateStatus = S["UpdateStatus"];
export type ProjectStatus = S["ProjectStatus"];
export type SyncStatus = S["SyncStatus"];
export type TableChanges = S["TableChanges"];
export type InventorySettings = S["InventorySettings"];
export type InventorySettingsChange = S["InventorySettingsChange"];
export type Root = S["Root"];
export type MatchStatus = S["MatchStatus"];
export type Progress = S["Progress"];
export type ProgressCounts = S["ProgressCounts"];
export type ScanStatus = S["ScanStatus"];
export type Strength = S["Strength"];
export type Ground = S["Ground"];
