// The app's state and actions, the web counterpart of the TUI's app.rs:
// selection state (mirrored in the URL), suggestions, results, and which
// groups are open and which lines show their details. Components only
// render it and call its actions; requests go through client.ts.
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import * as api from "./client.ts";
import { entityName, entityPill, pillKey } from "./display.ts";
import { lineEntity, outline, type Line } from "./outline.ts";
import { fromSearch, toQuery, toSearch, type Selection } from "./selection.ts";
import type { AlbumDetail, GroupKey, PerformanceDetail, Pill, Results, Suggestion } from "./types.ts";

/** The typing pause after which the suggestion list opens (ui.md, *Suggestion list*). */
export const SUGGEST_DELAY_MS = 250;

export type Expansion = { type: "performance"; detail: PerformanceDetail } | { type: "album"; detail: AlbumDetail };

export interface Message {
  kind: "info" | "error";
  text: string;
}

const EMPTY: Results = { nodes: [], hidden: 0 };

export class AppState {
  pills = $state<Pill[]>([]);
  text = $state("");
  /** Outermost first. */
  grouping = $state<GroupKey[]>([]);
  hideIndirect = $state(false);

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
  /** Fetched entities, by `kind:id` (lineEntity). */
  details = new SvelteMap<string, Expansion>();
  /** The selected line, by path. */
  selectedPath = $state<string | null>(null);
  message = $state<Message | null>(null);

  lines: Line[] = $derived(outline(this.results, this.resultsGrouping, (p) => this.isOpen(p)));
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
    return { pills: this.pills, text: this.text, grouping: this.grouping, hideIndirect: this.hideIndirect };
  }

  /** Takes the selection state from the URL's query string. */
  load(search: string) {
    const s = fromSearch(search);
    this.pills = s.pills;
    this.text = s.text;
    this.grouping = s.grouping;
    this.hideIndirect = s.hideIndirect;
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

  /** A pill, the grouping or hiding changed. */
  #changed() {
    this.#toUrl(true);
    void this.refresh();
  }

  setHideIndirect(hide: boolean) {
    if (hide === this.hideIndirect) return;
    this.hideIndirect = hide;
    this.#changed();
  }

  /** Changes the grouping; the selected entity stays selected, with its
   * parents opened. */
  regroup(grouping: GroupKey[]) {
    if (grouping.join() === this.grouping.join()) return;
    this.#reselect = this.selected ? lineEntity(this.selected) : null;
    this.grouping = grouping;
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
    const all = outline(this.results, this.resultsGrouping, () => true);
    const line = all.find((l) => lineEntity(l) === entity);
    if (!line) return;
    for (let p = line.parent; p !== null; p = all.find((l) => l.path === p)?.parent ?? null) {
      this.opened.set(p, true);
    }
    this.selectedPath = line.path;
  }

  /** Groups start closed, except a single one at the top. */
  isOpen(path: string): boolean {
    const set = this.opened.get(path);
    if (set !== undefined) return set;
    return this.results.nodes.length === 1 && this.results.nodes[0]!.type === "group" && !path.includes("/");
  }

  /** Whether a line's group can be opened: it has members. */
  static hasMembers(l: Line): boolean {
    return l.item.type === "group" && l.item.group.nodes.length > 0;
  }

  /** Whether a line can show details: rows and album headers. */
  static hasDetails(l: Line): boolean {
    return l.item.type === "result" || (l.item.type === "group" && l.item.group.key.type === "album");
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
    if (key === null || !AppState.hasDetails(l)) return;
    if (!this.details.has(key)) {
      try {
        const it = l.item;
        if (it.type === "result" && it.result.row.type === "performance") {
          this.details.set(key, { type: "performance", detail: await api.performance(it.result.row.id) });
        } else if (it.type === "result") {
          this.details.set(key, { type: "album", detail: await api.album(it.result.row.id) });
        } else if (it.type === "group") {
          this.details.set(key, { type: "album", detail: await api.album(it.group.key.id) });
        }
      } catch (e) {
        return this.error("details", e);
      }
    }
    this.expanded.add(l.path);
  }

  detailsOf(l: Line): Expansion | undefined {
    if (!this.expanded.has(l.path)) return undefined;
    const key = lineEntity(l);
    return key === null ? undefined : this.details.get(key);
  }

  play(l: Line) {
    const it = l.item;
    const what =
      it.type === "group" ? entityName(it.group.key) : it.type === "result" ? (it.result.row.type === "album" ? it.result.row.title : it.result.row.work) : null;
    if (what !== null) this.message = { kind: "info", text: `▶ playing (stub): ${what}` };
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

  /** →: opens a group; shows the details of a row or of an album without members. */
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

  /** Enter: shows or hides details; opens or closes a group that has none. */
  enter() {
    const l = this.selected;
    if (!l) return;
    if (AppState.hasDetails(l)) void this.toggleDetails(l);
    else this.toggleOpen(l);
  }
}
