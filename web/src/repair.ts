// A Repair: each error, and below it the change that would mend it. Nothing is changed before the
// user accepts.

import { button, el } from "./dom.ts";
import { STRINGS } from "./strings.ts";
import { HIGHEST, ROW } from "./tree.ts";
import type { Range, RepairRow, Snapshot } from "./types.ts";

export class RepairView {
  readonly accept = button(() => STRINGS.accept, "primary");
  readonly decline = button(() => STRINGS.decline, "secondary");
  private readonly reason = el("div", { class: "truncate px-2 py-1 text-label text-muted" });
  private readonly count = el("h2", {
    class:
      "border-y border-border bg-surface px-2 py-1 text-micro font-semibold tracking-wide text-muted uppercase shrink-0",
  });
  private readonly layer = el("div", { class: "absolute top-0 left-0 min-w-full" });
  private readonly space = el("div", { class: "relative" }, this.layer);
  private readonly list = el("div", {
    tabindex: 0,
    "aria-label": () => STRINGS.changes,
    role: "region",
    class: "min-h-0 flex-1 overflow-auto bg-panel -outline-offset-2 outline-accent focus-visible:outline-2",
  }, this.space);
  readonly element = el(
    "main",
    { class: "flex min-h-0 flex-1 flex-col" },
    this.reason,
    this.count,
    this.list,
    el(
      "div",
      { class: "flex shrink-0 justify-end gap-2 border-t border-border bg-surface p-2" },
      this.decline,
      this.accept,
    ),
  );
  private total = 0;

  constructor(private readonly snapshot: (from: number, to: number) => Snapshot) {
    this.list.addEventListener("scroll", () => {
      if (this.element.offsetHeight) this.draw();
    });
  }

  show(fileName: string): void {
    const { total_rows } = this.snapshot(0, 0).repair!;
    this.total = total_rows;
    this.space.style.height = `${Math.min(total_rows * ROW, HIGHEST)}px`;
    this.list.scrollTo(0, 0);
    this.write(fileName);
    this.focus();
  }

  /** The texts, in the language of the moment; the place in the list stays. */
  write(fileName: string): void {
    const { loading, errors } = this.snapshot(0, 0).repair!;
    this.reason.textContent = STRINGS.notWellFormed(loading ? fileName : STRINGS.theText);
    this.count.textContent = STRINGS.changesFor(errors);
    this.draw();
  }

  focus(): void {
    this.list.focus();
  }

  /** The keys the browser does not know. False when it is none of them. */
  scroll(key: string): boolean {
    const { list } = this;
    if (key === "j") list.scrollBy(0, ROW);
    else if (key === "k") list.scrollBy(0, -ROW);
    else if (key === "g") list.scrollTo(0, 0);
    else if (key === "G") list.scrollTo(0, list.scrollHeight);
    else return false;
    return true;
  }

  draw(): void {
    const { scrollTop, clientHeight } = this.list;
    const [hidden, shown] = [this.total * ROW - clientHeight, this.space.offsetHeight - clientHeight];
    // As in the tree: a browser does not draw an element as high as very many rows.
    const top = shown > 0 ? scrollTop * Math.max(1, hidden / shown) : 0;
    const first = Math.max(0, Math.floor(top / ROW) - 10);
    const { rows } = this.snapshot(first, first + Math.ceil(clientHeight / ROW) + 20).repair!;
    this.layer.style.top = `${scrollTop - (top - first * ROW)}px`;
    this.layer.replaceChildren(...rows.map(drawRow));
  }
}

function drawRow(row: RepairRow): HTMLElement {
  if ("Error" in row) {
    const { line, column, message } = row.Error;
    return el(
      "div",
      { class: "flex h-5 items-center gap-2 px-1 text-label whitespace-nowrap" },
      el("span", { class: "shrink-0 text-caption leading-none text-error" }, "✖"),
      el("span", { class: "min-w-12 shrink-0 font-mono text-dim" }, `${line}:${column}`),
      el("span", { class: "text-text" }, message),
    );
  }
  const isNew = "New" in row;
  const { line, text, changed } = isNew ? row.New : row.Old;
  return el(
    "div",
    {
      class: `flex h-5 items-center gap-2 pr-1 pl-6 font-mono text-label ${
        isNew ? "bg-added/15 text-added" : "bg-error/15 text-error"
      }`,
    },
    el("span", { class: "shrink-0" }, isNew ? "+" : "-"),
    el("span", { class: "min-w-6 shrink-0 text-dim" }, String(line)),
    el("span", { class: "whitespace-pre" }, ...marked(text, changed, isNew ? "bg-added/30" : "bg-error/30")),
  );
}

function marked(text: string, changed: Range[], color: string): (string | Node)[] {
  let at = 0;
  const parts: (string | Node)[] = [];
  for (const { start, end } of changed) {
    parts.push(text.slice(at, start), el("span", { class: `font-semibold ${color}` }, text.slice(start, end)));
    at = end;
  }
  return [...parts, text.slice(at)];
}
