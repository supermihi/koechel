// When the entity card is open, where, and for what (ui.md, *Entity card*):
// hovering a name opens it after a delay and leaving closes it again;
// right-clicking pins it.
import type { Target } from "./menu.ts";

/** Where the name is, or the pointer on a right click. */
export interface Anchor {
  left: number;
  top: number;
  bottom: number;
}

export interface OpenCard {
  anchor: Anchor;
  targets: Target[];
  pinned: boolean;
}

const OPEN_MS = 450;
/** If a card is open already, the next one follows sooner. */
const SWITCH_MS = 150;
const CLOSE_MS = 200;

export class CardState {
  open = $state.raw<OpenCard | null>(null);
  #opening: ReturnType<typeof setTimeout> | undefined;
  #closing: ReturnType<typeof setTimeout> | undefined;

  /** Event handlers for an element that names `targets`. Without targets, the
   * browser's context menu stays. */
  on(targets: Target[]) {
    return {
      onpointerenter: (e: PointerEvent) => {
        if (e.pointerType === "mouse" && targets.length) this.#hover(e.currentTarget as HTMLElement, targets);
      },
      onpointerleave: () => this.leave(),
      oncontextmenu: (e: MouseEvent) => {
        if (!targets.length) return;
        e.preventDefault();
        e.stopPropagation();
        this.#clear();
        this.open = { anchor: { left: e.clientX, top: e.clientY, bottom: e.clientY }, targets, pinned: true };
      },
    };
  }

  #hover(el: HTMLElement, targets: Target[]) {
    clearTimeout(this.#closing);
    if (this.open?.pinned) return;
    clearTimeout(this.#opening);
    this.#opening = setTimeout(
      () => {
        const r = el.getBoundingClientRect();
        this.open = { anchor: { left: r.left, top: r.top, bottom: r.bottom }, targets, pinned: false };
      },
      this.open ? SWITCH_MS : OPEN_MS,
    );
  }

  /** The pointer left a name or the card: the card closes unless it is
   * pinned or the pointer comes back, in the card or on a name. */
  leave() {
    clearTimeout(this.#opening);
    if (!this.open || this.open.pinned) return;
    clearTimeout(this.#closing);
    this.#closing = setTimeout(() => (this.open = null), CLOSE_MS);
  }

  /** The pointer is on the card. */
  hold() {
    clearTimeout(this.#closing);
  }

  pin() {
    if (this.open && !this.open.pinned) this.open = { ...this.open, pinned: true };
  }

  close() {
    this.#clear();
    this.open = null;
  }

  #clear() {
    clearTimeout(this.#opening);
    clearTimeout(this.#closing);
  }
}
