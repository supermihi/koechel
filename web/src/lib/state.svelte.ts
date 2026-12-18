// The app's state and actions, the web counterpart of the TUI's app.rs:
// selection state (mirrored in the URL), suggestions, results, and which
// groups are open and which lines show their details. Components only
// render it and call its actions; requests go through client.ts.
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import * as api from "./client.ts";
import { entityName, entityPill, pillKey } from "./display.ts";
import { contents, lineEntity, lineIs, lineTracklist, outline, type Line } from "./outline.ts";
import { fromSearch, toQuery, toSearch, type Selection } from "./selection.ts";
import { CardState } from "./card.svelte.ts";
import { defaultSortField, type GroupKey, type RecordingDetail, type Pill, type Results, type Sort, type SortField, type SortLevel, type Suggestion } from "./types.ts";

/** The typing pause after which the suggestion list opens (ui.md, *Suggestion list*). */
export const SUGGEST_DELAY_MS = 250;

const ZEN_KEY = "koechel.zen";
const COVER_SIZE_KEY = "koechel.coverSize";

/** The cover sizes to choose from, in pixels; 0 is no covers. */
export const COVER_SIZES: readonly number[] = [0, 24, 32, 40, 56, 72, 96];
const DEFAULT_COVER_SIZE = 40;

function storedCoverSize(): number {
  const stored = localStorage.getItem(COVER_SIZE_KEY);
  const size = Number(stored);
  return stored !== null && COVER_SIZES.includes(size) ? size : DEFAULT_COVER_SIZE;
}

export interface Message {
  kind: "info" | "error";
  text: string;
}

const EMPTY: Results = { nodes: [], counts: { albums: 0, recordings: 0, works: 0, composers: 0, performers: 0, indirect: 0 } };

export class AppState {
  pills = $state<Pill[]>([]);
  text = $state("");
  /** Outermost first. */
  grouping = $state<GroupKey[]>([]);
  /** The levels not ordered by relevance. A key turned off keeps its order. */
  sort = $state<Sort[]>([]);

  /** Only the core data is shown (ui.md, *Settings*); kept in the browser. */
  zen = $state(localStorage.getItem(ZEN_KEY) === "true");

  setZen(on: boolean) {
    this.zen = on;
    localStorage.setItem(ZEN_KEY, String(on));
  }

  /** The size of an album cover in the results, 0 for none; kept in the browser. */
  coverSize = $state(storedCoverSize());

  setCoverSize(size: number) {
    this.coverSize = size;
    localStorage.setItem(COVER_SIZE_KEY, String(size));
  }

  /** Display names of pills, by `kind:id`: from the suggestion picked, else fetched. */
  names = new SvelteMap<string, string>();
  suggestions = $state.raw<Suggestion[]>([]);
  suggestionIndex = $state(0);

  /** The results with the grouping they were requested with. */
  results = $state.raw<Results>(EMPTY);
  resultsGrouping = $state.raw<GroupKey[]>([]);
  /** A request for results is under way. */
  loading = $state(false);

  /** Groups opened or closed by the user, by path; kept across queries. */
  opened = new SvelteMap<string, boolean>();
  /** Lines showing their details, by path; kept across queries. */
  expanded = new SvelteSet<string>();
  /** Fetched recordings, by `kind:id` (lineEntity). */
  details = new SvelteMap<string, RecordingDetail>();
  /** The selected line, by path. */
  selectedPath = $state<string | null>(null);
  message = $state<Message | null>(null);
  /** The entity card. */
  card = new CardState();

  lines: Line[] = $derived(outline(this.results, this.resultsGrouping, this.pills, (p) => this.isOpen(p)));
  /** The selected line's index: the line at `selectedPath`, else the first that is no divider. */
  selectedIndex: number = $derived.by(() => {
    const i = this.lines.findIndex((l) => l.path === this.selectedPath);
    return i >= 0 ? i : this.lines.findIndex((l) => l.item.type !== "divider");
  });
  selected: Line | undefined = $derived(this.lines[this.selectedIndex]);

  #resultsSeq = 0;
  #suggestSeq = 0;
  #suggestTimer: ReturnType<typeof setTimeout> | undefined;
  /** After a regrouping: the entity to select once the results are there. */
  #reselect: string | null = null;

  selection(): Selection {
    return { pills: this.pills, text: this.text, grouping: this.grouping, sort: this.sort };
  }

  /** Takes the selection state from the URL's query string. */
  load(search: string) {
    const s = fromSearch(search);
    this.pills = s.pills;
    this.text = s.text;
    this.grouping = s.grouping;
    this.sort = s.sort;
    this.closeSuggestions();
    for (const p of s.pills) void this.#name(p);
    void this.refresh();
  }

  pillName(p: Pill): string {
    return this.names.get(pillKey(p)) ?? pillKey(p);
  }

  async #name(p: Pill) {
    if (this.names.has(pillKey(p))) return;
    try {
      const name = await api.pillName(p);
      if (name !== null) this.names.set(pillKey(p), name);
    } catch (e) {
      this.error("name", e);
    }
  }

  /** Writes the selection to the URL: a new history entry for pills and
   * grouping, the same one for typing. */
  #toUrl(push: boolean) {
    const url = `${location.pathname}${toSearch(this.selection())}`;
    if (url === `${location.pathname}${location.search}`) return;
    if (push) history.pushState(null, "", url);
    else history.replaceState(null, "", url);
  }

  error(what: string, e: unknown) {
    this.message = { kind: "error", text: `${what}: ${e instanceof Error ? e.message : String(e)}` };
  }

  // ── Search field ──────────────────────────────────────────────────────

  /** New search field text: results now, suggestions after a typing pause. */
  setText(text: string) {
    const changed = text.trim() !== this.text.trim();
    this.text = text;
    this.suggestions = [];
    clearTimeout(this.#suggestTimer);
    this.#suggestTimer = setTimeout(() => void this.refreshSuggestions(), SUGGEST_DELAY_MS);
    this.#toUrl(false);
    if (changed) void this.refresh();
  }

  closeSuggestions() {
    clearTimeout(this.#suggestTimer);
    this.#suggestSeq++;
    this.suggestions = [];
  }

  moveSuggestion(by: number) {
    const last = this.suggestions.length - 1;
    this.suggestionIndex = Math.max(0, Math.min(last, this.suggestionIndex + by));
  }

  /** Turns a suggestion into a pill; the words it did not match stay. */
  pick(index = this.suggestionIndex) {
    const s = this.suggestions[index];
    if (!s) return;
    const pill = entityPill(s.entity);
    this.names.set(pillKey(pill), entityName(s.entity));
    this.pills = [...this.pills, pill];
    this.text = s.remaining_text ? `${s.remaining_text} ` : "";
    this.closeSuggestions();
    this.#changed();
  }

  addPill(pill: Pill, name: string) {
    if (this.pills.some((p) => pillKey(p) === pillKey(pill))) return;
    this.names.set(pillKey(pill), name);
    this.pills = [...this.pills, pill];
    this.closeSuggestions();
    this.#changed();
  }

  removePill(index: number) {
    this.pills = this.pills.filter((_, i) => i !== index);
    this.#changed();
  }

  async refreshSuggestions() {
    const seq = ++this.#suggestSeq;
    this.suggestionIndex = 0;
    if (!this.text.trim()) {
      this.suggestions = [];
      return;
    }
    try {
      const s = await api.suggest(toQuery(this.selection()));
      if (seq === this.#suggestSeq) this.suggestions = s;
    } catch (e) {
      if (seq === this.#suggestSeq) this.suggestions = [];
      this.error("suggest", e);
    }
  }

  // ── Results ───────────────────────────────────────────────────────────

  /** A pill or the grouping changed. */
  #changed() {
    this.#toUrl(true);
    void this.refresh();
  }

  /** Changes the grouping; the selected entity stays selected, with its
   * parents opened. */
  regroup(grouping: GroupKey[]) {
    if (grouping.join() === this.grouping.join()) return;
    this.#reselect = this.selected ? lineEntity(this.selected) : null;
    this.grouping = grouping;
    this.#changed();
  }

  /** The order of a level, its default if none is set. */
  sortOf(level: SortLevel): Sort {
    return this.sort.find((s) => s.level === level) ?? { level, by: defaultSortField(level), descending: false };
  }

  /** Orders a level; its default, ascending, is left out of the query. */
  setSort(level: SortLevel, by: SortField, descending: boolean) {
    const others = this.sort.filter((s) => s.level !== level);
    this.sort = by === defaultSortField(level) && !descending ? others : [...others, { level, by, descending }];
    this.#changed();
  }

  /** Adds a key at the innermost level, or removes it. */
  toggleGroupKey(key: GroupKey) {
    this.regroup(this.grouping.includes(key) ? this.grouping.filter((k) => k !== key) : [...this.grouping, key]);
  }

  /** Re-runs the query; a response to an older query is dropped. */
  async refresh() {
    const seq = ++this.#resultsSeq;
    const query = toQuery(this.selection());
    this.loading = true;
    try {
      const results = await api.results(query);
      if (seq !== this.#resultsSeq) return;
      this.results = results;
      this.resultsGrouping = query.grouping;
      this.#afterRegroup();
    } catch (e) {
      if (seq !== this.#resultsSeq) return;
      this.results = EMPTY;
      this.error("results", e);
    } finally {
      if (seq === this.#resultsSeq) this.loading = false;
    }
  }

  #afterRegroup() {
    const entity = this.#reselect;
    this.#reselect = null;
    if (entity === null) return;
    const all = outline(this.results, this.resultsGrouping, this.pills, () => true);
    const line = all.find((l) => lineIs(l, entity));
    if (!line) return;
    for (let p = line.parent; p !== null; p = all.find((l) => l.path === p)?.parent ?? null) {
      this.opened.set(p, true);
    }
    this.selectedPath = line.path;
  }

  /** Headers start closed, except a single one at the top. */
  isOpen(path: string): boolean {
    const set = this.opened.get(path);
    if (set !== undefined) return set;
    if (path.includes("/")) return false;
    const top = outline(this.results, this.resultsGrouping, this.pills, () => false);
    return top.filter((l) => l.item.type === "group").length === 1;
  }

  /** Whether a line's group can be opened: it has members. */
  static hasMembers(l: Line): boolean {
    return l.item.type === "group" && contents(l.item.header).nodes.length > 0;
  }

  /** Whether a line can show details: only a recording of several tracks
   * has any, its track list (D53). */
  static hasDetails(l: Line): boolean {
    return lineTracklist(l) !== null;
  }

  select(path: string) {
    this.selectedPath = path;
  }

  toggleOpen(l: Line) {
    if (!AppState.hasMembers(l)) return;
    this.opened.set(l.path, !this.isOpen(l.path));
  }

  async toggleDetails(l: Line) {
    if (this.expanded.delete(l.path)) return;
    const key = lineEntity(l);
    const row = lineTracklist(l);
    if (key === null || row === null) return;
    if (!this.details.has(key)) {
      try {
        this.details.set(key, await api.recording(row.id));
      } catch (e) {
        return this.error("details", e);
      }
    }
    this.expanded.add(l.path);
  }

  detailsOf(l: Line): RecordingDetail | undefined {
    if (!this.expanded.has(l.path)) return undefined;
    const key = lineEntity(l);
    return key === null ? undefined : this.details.get(key);
  }

  // ── Keyboard in the result list (as in the TUI) ─────────────────────

  #rowAt(from: number, step: 1 | -1): number | null {
    for (let i = from; i >= 0 && i < this.lines.length; i += step) {
      if (this.lines[i]!.item.type !== "divider") return i;
    }
    return null;
  }

  move(by: number) {
    const step = by > 0 ? 1 : -1;
    const target = Math.max(0, Math.min(this.lines.length - 1, this.selectedIndex + by));
    const i = this.#rowAt(target, step) ?? this.#rowAt(target, by > 0 ? -1 : 1);
    if (i !== null) this.selectedPath = this.lines[i]!.path;
  }

  moveTo(end: "first" | "last") {
    const i = end === "first" ? this.#rowAt(0, 1) : this.#rowAt(this.lines.length - 1, -1);
    if (i !== null) this.selectedPath = this.lines[i]!.path;
  }

  /** →: opens a group; shows a recording's track list. */
  right() {
    const l = this.selected;
    if (!l) return;
    if (AppState.hasMembers(l)) {
      if (!this.isOpen(l.path)) this.opened.set(l.path, true);
    } else if (!this.expanded.has(l.path)) void this.toggleDetails(l);
  }

  /** ←: hides the details, else closes the group, else goes to the parent. */
  left() {
    const l = this.selected;
    if (!l) return;
    if (this.expanded.delete(l.path)) return;
    if (AppState.hasMembers(l) && this.isOpen(l.path)) this.opened.set(l.path, false);
    else if (l.parent !== null) this.selectedPath = l.parent;
  }

  /** Enter: shows or hides a recording's track list; opens or closes a group. */
  enter() {
    const l = this.selected;
    if (!l) return;
    if (AppState.hasDetails(l)) void this.toggleDetails(l);
    else this.toggleOpen(l);
  }
}
