// Nodes dragged over the tree with a mouse or a pen. Where they would go, and whether they can, the core
// says; here are the pointer, the scrolling and the rows that open on the way.
//
// A finger scrolls instead, and opens the menu.

import type { Session } from "./core.ts";
import { el } from "./dom.ts";
import { ROW, type Tree } from "./tree.ts";
import type { DropPlace, DropZone, NodeId } from "./types.ts";

/** Pixels that the pointer moves before a press is a drag. */
const START = 5;
/** Pixels from the top or bottom of the tree where it scrolls, and how many rows a second. */
const EDGE = 32;
const SLOWEST = 4;
const FASTEST = 30;
/** Milliseconds over a closed row until it opens. */
const REST = 600;

/** The rest of the page, for a drag. */
export interface Page {
  session(): Session;
  /** Selects the Node of a row, unless it is among several selected ones. `null`: nothing can be done now. */
  begin(id: NodeId): Dragged | null;
  /** The dragged Nodes selected again: opening a row leaves only one of them. Gives the one to move. */
  restore(dragged: Dragged): NodeId;
  /** `follow`: see `Tree.refresh`. */
  refresh(follow?: boolean): void;
  /** Whether the selected Node is inside this one. */
  isInside(id: NodeId): boolean;
  /** Shows why not; `null` shows nothing. */
  tell(reason: string | null): void;
}

export interface Dragged {
  moved: NodeId;
  /** Their first and last row, when they are several. */
  several: [first: NodeId, last: NodeId] | null;
  label: string;
}

export class Drag {
  private pressed: { id: NodeId; pointer: number } | null = null;
  /** The last place of the pointer, in the window. */
  private x = 0;
  private y = 0;
  private dragged: Dragged | null = null;
  /** The press has been a drag, and has not ended: neither its click nor a menu is wanted. */
  private wasDrag = false;
  private swallows = false;
  private place: DropPlace | null = null;
  /** What `place` was asked for; "" asks again. */
  private asked = "";
  private opened: NodeId[] = [];
  private resting: { id: NodeId; timer: ReturnType<typeof setTimeout> } | null = null;
  private scrolling = false;
  private readonly chip = el("span", {
    "data-chip": true,
    "aria-hidden": "true",
    class:
      "pointer-events-none fixed z-20 inline-block max-w-48 truncate rounded-control border border-border bg-surface px-1.5 font-mono text-label text-text shadow-menu",
  });

  constructor(private readonly tree: Tree, private readonly page: Page) {
    tree.onPlace = () => {
      this.asked = "";
      this.update();
    };
    addEventListener("pointerdown", (event) => this.press(event));
    addEventListener("pointermove", (event) => this.move(event));
    addEventListener("pointerup", (event) => this.release(event));
    addEventListener("pointercancel", () => this.end());
    addEventListener("blur", () => this.end());
    addEventListener("click", (event) => {
      if (this.swallows) event.stopImmediatePropagation();
    }, true);
    addEventListener("contextmenu", (event) => {
      if (!this.wasDrag) return;
      event.preventDefault();
      event.stopImmediatePropagation();
    }, true);
    // Any other key would change what is dragged.
    addEventListener("keydown", (event) => {
      if (!this.dragged) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      if (event.key !== "Escape") return;
      this.end();
      this.page.tell(null);
    }, true);
  }

  get active(): boolean {
    return this.dragged !== null;
  }

  private press(event: PointerEvent): void {
    this.end();
    this.wasDrag = false;
    this.pressed = null;
    if (event.button !== 0 || event.pointerType === "touch" || event.shiftKey || event.ctrlKey) return;
    const target = event.target as Element;
    const row = target.closest<HTMLElement>("[role=treeitem]");
    if (!row || target.closest("[data-fold], [data-menu]")) return;
    this.pressed = { id: Number(row.dataset.id), pointer: event.pointerId };
    [this.x, this.y] = [event.clientX, event.clientY];
  }

  private move(event: PointerEvent): void {
    if (event.pointerId !== this.pressed?.pointer) return;
    // Another button too, or a release that never came.
    if (event.buttons !== 1) return this.end();
    if (!this.dragged) {
      if (Math.hypot(event.clientX - this.x, event.clientY - this.y) < START || this.wasDrag) return;
      this.start();
      if (!this.dragged) return;
    }
    [this.x, this.y] = [event.clientX, event.clientY];
    this.chip.style.left = `${Math.min(this.x + 10, innerWidth - this.chip.offsetWidth - 4)}px`;
    this.chip.style.top = `${Math.min(this.y + 12, innerHeight - this.chip.offsetHeight - 4)}px`;
    this.update();
  }

  private start(): void {
    this.wasDrag = true;
    const { id, pointer } = this.pressed!;
    const dragged = this.page.begin(id);
    if (!dragged) return;
    const refusal = this.showDragged(dragged.moved);
    // Scrolling to the selected row would take the tree away under the pointer.
    this.tree.stays = refusal === null;
    this.page.refresh();
    if (refusal !== null) return this.page.tell(refusal);
    this.dragged = dragged;
    this.tree.element.setPointerCapture(pointer);
    this.chip.textContent = dragged.label;
    document.body.append(this.chip);
  }

  /** For the next time the tree is drawn. Gives the reason when they cannot be dragged. */
  private showDragged(moved: NodeId): string | null {
    const session = this.page.session();
    const rows = session.dragged(moved);
    if ("message" in rows) return rows.message;
    this.tree.dragged = { ...rows, depth: session.snapshot(rows.start, rows.start + 1).rows[0].depth };
    return null;
  }

  private release(event: PointerEvent): void {
    if (event.pointerId !== this.pressed?.pointer) return;
    if (this.wasDrag) {
      // Its click comes right after, if it comes.
      this.swallows = true;
      setTimeout(() => this.swallows = false);
    }
    this.end(this.place);
    this.wasDrag = false;
    this.pressed = null;
  }

  /** Without a `place` nothing changes. */
  private end(place: DropPlace | null = null): void {
    const { dragged, opened } = this;
    if (!dragged) return;
    this.stopResting();
    this.chip.remove();
    this.dragged = this.place = null;
    this.opened = [];
    const session = this.page.session();
    const refusal = place && session.dispatch({ MoveTo: [dragged.moved, place.target, place.position] });
    const isMoved = place !== null && refusal === null;
    const toClose = opened.filter((id) => !(isMoved && this.page.isInside(id)));
    for (const id of toClose.reverse()) session.dispatch({ ToggleCollapse: id });
    if (toClose.length) this.page.restore(dragged);
    this.tree.dragged = null;
    this.tree.showPlace(null);
    if (isMoved) this.tree.stays = false;
    this.page.refresh(isMoved);
    this.tree.stays = false;
    if (place) this.page.tell(refusal?.message ?? null);
  }

  /** Asks for the place under the pointer and shows it. */
  private update(): void {
    if (!this.dragged) return;
    const box = this.tree.element.getBoundingClientRect();
    if (this.towards(box) !== 0 && !this.scrolling) {
      this.scrolling = true;
      requestAnimationFrame((now) => this.scroll(now));
    }
    const isOver = this.x >= box.left && this.x < box.right && this.y >= box.top && this.y < box.bottom;
    const at = isOver ? this.tree.at(this.x, this.y) : null;
    let zone: DropZone = "Top";
    if (at?.row) {
      const parts = at.row.kind === "Element" ? 4 : 2;
      const part = Math.floor(at.down * parts);
      zone = part === 0 ? "Top" : part === parts - 1 ? "Bottom" : "Middle";
    }
    const asked = at ? `${at.index} ${zone} ${zone === "Bottom" ? at.depth : ""}` : "outside";
    if (asked === this.asked) return;
    this.asked = asked;
    const found = at && this.page.session().dropAt(this.dragged.moved, at.index, zone, at.depth);
    const isRefused = found !== null && "message" in found;
    this.place = isRefused ? null : found;
    this.page.tell(isRefused ? found.message : null);
    this.tree.showPlace(this.place ?? "none");
    const closed = this.place && zone === "Middle" && at!.row!.fold === "Collapsed" ? at!.row!.id : null;
    if (closed === this.resting?.id) return;
    this.stopResting();
    if (closed !== null) this.resting = { id: closed, timer: setTimeout(() => this.open(closed), REST) };
  }

  private stopResting(): void {
    clearTimeout(this.resting?.timer);
    this.resting = null;
  }

  private open(id: NodeId): void {
    this.resting = null;
    const dragged = this.dragged!;
    this.page.session().dispatch({ ToggleCollapse: id });
    this.opened.push(id);
    dragged.moved = this.page.restore(dragged);
    this.showDragged(dragged.moved);
    this.page.refresh();
  }

  /** Rows a second that the tree scrolls, downwards when above 0. */
  private towards({ top, bottom }: DOMRect): number {
    const speed = (near: number) => SLOWEST + (FASTEST - SLOWEST) * Math.min(1, near / EDGE);
    if (this.y < top + EDGE) return -speed(top + EDGE - this.y);
    if (this.y > bottom - EDGE) return speed(this.y - bottom + EDGE);
    return 0;
  }

  private scroll(before: number): void {
    requestAnimationFrame((now) => {
      const speed = this.dragged ? this.towards(this.tree.element.getBoundingClientRect()) : 0;
      this.scrolling = speed !== 0 && this.tree.scrollBy(speed * ROW * Math.min(now - before, 100) / 1000);
      if (this.scrolling) this.scroll(now);
    });
  }
}
