// The Document tree: only the rows near the window are drawn, inside an element as high as all.

import { COLORS } from "./colors.ts";
import { el, MENU, problemMark } from "./dom.ts";
import { STRINGS } from "./strings.ts";
import type { DropPlace, NodeId, Range, Snapshot, ViewRow } from "./types.ts";

export const ROW = 20;
const STEP = 12;
/** Left of the first level. */
const INDENT = 4;
/** Firefox stops drawing an element somewhere above 16 million pixels. */
export const HIGHEST = 15_000_000;
/** The least a row shows after its indentation. */
const LEAST_TEXT = 240;
/** Enough for any window; a text can be megabytes long. */
const LONGEST_TEXT = 1000;

export class Tree {
  readonly element = el("div", {
    role: "tree",
    "aria-multiselectable": "true",
    tabindex: 0,
    "aria-label": () => STRINGS.documentTree,
    class: "group/tree relative min-h-0 flex-1 overflow-auto bg-panel outline-none data-[drop=none]:cursor-not-allowed",
  });
  private readonly space = el("div", { role: "presentation", class: "relative" });
  private readonly layer = el("div", { role: "presentation", class: "absolute inset-x-0" });
  /** Pixels above the window, if the element were as high as all rows. */
  private top = 0;
  /** What `scrollTop` was set to, to know the user's scrolling from ours. */
  private set = 0;
  private total = 0;
  private first = 0;
  private held: ViewRow[] = [];
  /** `to`: the row after the last one that is selected; `from` is not `row` only with several. */
  private selected: { id: NodeId; row: number; from: number; to: number } | null = null;
  /** The rows that are dragged and how deep the first is, as they are drawn from the next time on. */
  dragged: Range & { depth: number } | null = null;
  /** `refresh` does not scroll to the selected row. */
  stays = false;
  /** Told when other rows are in the window, or at another place. */
  onPlace = () => {};
  /** Where the dragged rows would go. */
  private line: number | null = null;
  private readonly lineMark = el(
    "div",
    {
      role: "presentation",
      "data-line": true,
      hidden: true,
      class: "pointer-events-none absolute right-1 h-0.5 bg-accent",
    },
    el("span", { class: "absolute -top-0.5 -left-1 size-1.5 rounded-full border border-accent bg-panel" }),
  );

  constructor(private readonly snapshot: (from: number, to: number) => Snapshot) {
    this.space.append(this.layer, this.lineMark);
    this.element.append(this.space);
    this.element.addEventListener("scroll", () => this.onScroll());
  }

  /** Whole rows in the window. */
  get page(): number {
    return Math.max(1, Math.floor(this.element.clientHeight / ROW));
  }

  row(index: number): ViewRow | undefined {
    const held = this.held[index - this.first];
    if (held) return held;
    // It is about to be selected: the next Snapshot is taken there, not where the window is now.
    this.top = this.reach(index);
    return this.snapshot(index, index + 1).rows[0];
  }

  /** What is at this point of the browser's window: the row, how far down in it from 0 to 1, and how deep. */
  at(x: number, y: number): { index: number; row: ViewRow | undefined; down: number; depth: number } {
    const { left, top } = this.element.getBoundingClientRect();
    const rows = (this.top + y - top) / ROW;
    const index = Math.min(Math.floor(rows), this.total);
    const depth = Math.max(0, Math.floor((x - left + this.element.scrollLeft - INDENT) / STEP));
    return { index, row: this.held[index - this.first], down: rows - index, depth };
  }

  /** False at the end. */
  scrollBy(pixels: number): boolean {
    const top = Math.max(0, Math.min(this.top + pixels, this.total * ROW - this.element.clientHeight));
    if (top === this.top) return false;
    this.top = top;
    if (this.holdsWindow()) {
      this.scroll();
    } else {
      this.take();
      this.draw();
    }
    return true;
  }

  /** A line above a row, or a frame around it. `none`: the pointer is where nothing can go. */
  showPlace(place: DropPlace | "none" | null): void {
    if (place === null) delete this.element.dataset.drop;
    else this.element.dataset.drop = place === "none" ? "none" : "";
    for (const row of this.layer.querySelectorAll("[data-into]")) row.removeAttribute("data-into");
    const shown = place === "none" ? null : place;
    this.line = null;
    if (shown?.position === "Inside") {
      this.layer.children[shown.line_row - this.first]?.setAttribute("data-into", "");
    } else if (shown) {
      this.line = shown.line_row;
      this.lineMark.style.left = `${shown.line_depth * STEP + INDENT}px`;
    }
    this.placeLine();
  }

  private placeLine(): void {
    const { line } = this;
    this.lineMark.hidden = line === null || line < this.first || line > this.first + this.held.length;
    // Whole also above the first row and below the last.
    if (line !== null) {
      const top = Math.max(0, Math.min(line * ROW - 1, this.total * ROW - 2));
      this.lineMark.style.top = `${top + this.shift()}px`;
    }
  }

  /** For another document. */
  reset(): void {
    this.top = 0;
    this.selected = null;
  }

  /**
   * Draws what is there now. Scrolls to the selected row when that is another one or elsewhere, or
   * with `follow`; else the place the user scrolled to stays.
   */
  refresh(follow = false): Snapshot {
    let snapshot = this.take();
    this.total = snapshot.total_rows;
    const { selection } = snapshot;
    const row = selection?.row ?? null;
    let top = this.top;
    if (selection && row !== null) {
      if (follow || (!this.stays && (selection.id !== this.selected?.id || row !== this.selected.row))) {
        top = this.reach(row);
        follow = true;
      }
      const { start: from, end: to } = selection.several?.rows ?? { start: row, end: row + 1 };
      this.selected = { id: selection.id, row, from, to };
    } else {
      this.selected = null;
      follow = false;
    }
    this.top = Math.max(0, Math.min(top, this.total * ROW - this.element.clientHeight));
    if (!this.holdsWindow()) snapshot = this.take();
    this.draw();
    if (follow && row !== null) this.showIndent(this.row(row)!.depth);
    return snapshot;
  }

  /** The `top` closest to now that has `row` in the window. */
  private reach(row: number): number {
    const height = Math.max(ROW, this.element.clientHeight);
    return Math.min(Math.max(this.top, (row + 1) * ROW - height), row * ROW);
  }

  private take(): Snapshot {
    const [at, page] = [Math.floor(this.top / ROW), this.page];
    this.first = Math.max(0, at - page);
    const snapshot = this.snapshot(this.first, at + 2 * page + 2);
    this.held = snapshot.rows;
    return snapshot;
  }

  private holdsWindow(): boolean {
    const end = Math.min(this.total, Math.ceil((this.top + this.element.clientHeight) / ROW));
    return this.first <= Math.floor(this.top / ROW) && end <= this.first + this.held.length;
  }

  private onScroll(): void {
    const { scrollTop, clientHeight } = this.element;
    // Hidden, it is at the top, whatever was seen.
    if (clientHeight === 0) return;
    if (Math.abs(scrollTop - this.set) < 1) return;
    const [hidden, shown] = [this.total * ROW - clientHeight, this.space.offsetHeight - clientHeight];
    this.top = shown > 0 ? scrollTop * Math.max(1, hidden / shown) : 0;
    this.set = scrollTop;
    if (this.holdsWindow()) {
      this.place();
    } else {
      this.take();
      this.draw();
    }
  }

  private draw(): void {
    const deepest = this.held.reduce((most, row) => Math.max(most, row.depth), 0);
    this.space.style.height = `${Math.min(this.total * ROW, HIGHEST)}px`;
    this.space.style.minWidth = `${deepest * STEP + LEAST_TEXT}px`;
    this.layer.replaceChildren(...this.held.map((row, index) => {
      const at = this.first + index;
      const { selected } = this;
      const isSelected = selected !== null && selected.from <= at && at < selected.to;
      const element = drawRow(row, isSelected, row.id === selected?.id);
      // A comment beside the Node that it goes with.
      const { dragged } = this;
      const goesAlong = dragged !== null && dragged.start <= at && at < dragged.end && row.kind === "Comment" &&
        row.depth === dragged.depth;
      element.toggleAttribute("data-along", goesAlong && !isSelected);
      return element;
    }));
    if (this.selected && this.held.some((row) => row.id === this.selected!.id)) {
      this.element.setAttribute("aria-activedescendant", `row-${this.selected.id}`);
    } else {
      this.element.removeAttribute("aria-activedescendant");
    }
    this.scroll();
  }

  /** Brings the window to `top`. */
  private scroll(): void {
    const { clientHeight } = this.element;
    const [hidden, shown] = [this.total * ROW - clientHeight, this.space.offsetHeight - clientHeight];
    const wanted = hidden > 0 ? this.top * Math.min(1, shown / hidden) : 0;
    if (Math.abs(this.element.scrollTop - wanted) >= 1) this.element.scrollTop = wanted;
    this.set = this.element.scrollTop;
    this.place();
  }

  /** Puts the rows where the window is; they stay in place while nothing is scaled. */
  private place(): void {
    this.layer.style.top = `${this.first * ROW + this.shift()}px`;
    this.placeLine();
    this.onPlace();
  }

  /** Between where a row would be and where it is. */
  private shift(): number {
    return this.total * ROW > HIGHEST ? this.set - this.top : 0;
  }

  private showIndent(depth: number): void {
    const { scrollLeft, clientWidth } = this.element;
    const x = depth * STEP;
    if (x < scrollLeft || x + LEAST_TEXT > scrollLeft + clientWidth) {
      this.element.scrollLeft = Math.max(0, x + LEAST_TEXT - clientWidth);
    }
  }
}

/** A row in a few words. */
export function label(row: ViewRow): string {
  const [before, after, , shows] = frame(row);
  return `${before}${shows(row.text.slice(0, 100))}${after}`;
}

/** `current`: the one that the keys move from. */
function drawRow(row: ViewRow, selected: boolean, current: boolean): HTMLElement {
  const [before, after, color, shows] = frame(row);
  const text = el("span", { class: "truncate font-mono" }, frameMark(before, row));
  let at = 0;
  let next = 0;
  const shown = row.text.slice(0, LONGEST_TEXT);
  /** The text from `at` to `end`, in its colors. */
  const colored = (end: number) => {
    while (at < end) {
      while (next < row.colors.length && row.colors[next].end <= at) next++;
      const color = row.colors[next];
      const inside = color !== undefined && color.start <= at;
      const to = Math.min(end, color === undefined ? end : inside ? color.end : color.start);
      const part = shows(shown.slice(at, to));
      text.append(inside ? el("span", { class: COLORS[color.kind] }, part) : part);
      at = to;
    }
  };
  for (const { start, end } of row.matches) {
    colored(Math.min(start, shown.length));
    text.append(
      el("mark", { class: "bg-transparent font-semibold text-accent underline" }, shows(shown.slice(start, end))),
    );
    at = end;
  }
  colored(shown.length);
  text.append(frameMark(after, row));
  if (row.preview) text.append(el("span", { class: "text-muted" }, ` ${row.preview}`));
  const element = el(
    "div",
    {
      role: "treeitem",
      id: `row-${row.id}`,
      "data-id": row.id,
      "aria-level": row.depth + 1,
      "aria-selected": String(selected),
      "data-current": current,
      class:
        `group/row flex h-5 cursor-default items-center gap-1 rounded-control pr-1 text-body select-none hover:bg-hover data-into:bg-hover data-along:bg-selected/50 aria-selected:bg-selected -outline-offset-2 outline-accent group-[:focus-visible:not([data-drop])]/tree:data-current:outline-2 data-into:outline-2 group-data-[drop=none]/tree:cursor-not-allowed ${color}`,
      style: `padding-left:${row.depth * STEP + INDENT}px`,
    },
    el(
      "span",
      { class: "w-3 shrink-0 self-stretch text-muted", "data-fold": row.fold !== null, "aria-hidden": "true" },
      row.fold === null ? "" : row.fold === "Expanded" ? "▾" : "▸",
    ),
  );
  if (row.fold !== null) element.setAttribute("aria-expanded", String(row.fold === "Expanded"));
  if (row.problem) element.append(problemMark(row.problem));
  if (typeof row.kind === "object" && "Text" in row.kind && row.kind.Text.cdata) {
    element.append(el("span", { class: "shrink-0 text-micro text-dim" }, STRINGS.cdata));
  }
  element.append(
    text,
    el("span", {
      "data-menu": "⋮",
      "aria-hidden": "true",
      class: `sticky right-0 ${MENU} group-hover/row:visible group-data-current/row:visible`,
    }),
  );
  return element;
}

/** `<` and `>`; those of a comment have its color. */
const frameMark = (mark: string, { kind }: ViewRow) =>
  kind === "Element" ? el("span", { class: COLORS.Mark }, mark) : mark;

const SIGNS: Record<string, string> = { " ": "·", "\t": "→", "\n": "↵", "\r": "" };
/** For a text of only white space: it would look like an empty row. */
const signs = (text: string) => text.replace(/[ \t\r\n]/g, (space) => SIGNS[space]);
const asItIs = (text: string) => text;

/** What stands around the text of a row, its color, and how the text shows. */
function frame({ kind, text }: ViewRow): [before: string, after: string, color: string, (text: string) => string] {
  if (kind === "Element") return ["<", ">", "text-text", asItIs];
  if (kind === "Comment") return ["<!--", "-->", COLORS.Comment, asItIs];
  if ("Declaration" in kind) return ["", "", COLORS.Declaration, asItIs];
  return /^[ \t\r\n]+$/.test(text) ? ["", "", "text-muted", signs] : ["", "", "text-text", asItIs];
}
