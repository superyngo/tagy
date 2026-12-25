// The Problems list, below the tree. Only the entries near its window are drawn.

import { el, iconButton, problemMark } from "./dom.ts";
import { STRINGS } from "./strings.ts";
import { HIGHEST, ROW } from "./tree.ts";
import type { NodeId, Problem } from "./types.ts";

/** At the end of an entry. For the mouse: on the keyboard it is `m`. */
const fixButton = () =>
  el("span", {
    "data-fix": true,
    title: STRINGS.fixTitle,
    class:
      "ml-auto shrink-0 rounded-control px-1.5 text-micro leading-5 font-semibold text-accent hover:bg-accent hover:text-accent-ink",
  }, STRINGS.fix);

export class ProblemList {
  readonly close = iconButton(() => STRINGS.closeProblems, "M6 6l12 12M18 6L6 18");
  private readonly place = el("span", { class: "font-semibold text-muted" });
  private readonly layer = el("div", { role: "presentation", class: "absolute inset-x-0" });
  private readonly space = el("div", { role: "presentation", class: "relative" }, this.layer);
  readonly list = el("div", {
    role: "listbox",
    tabindex: 0,
    "data-problems": true,
    "aria-label": () => STRINGS.problems,
    class: "group/problems min-h-0 flex-1 overflow-y-auto bg-panel outline-none",
  }, this.space);
  /** As high as its entries, at most a third of the window. */
  readonly element = el(
    "section",
    { class: "flex max-h-1/3 shrink-0 flex-col border-t border-border", hidden: true },
    el(
      "div",
      { class: "flex shrink-0 items-center gap-2 border-b border-border bg-surface px-2 py-1 text-micro" },
      el("h2", { class: "flex-1 font-semibold tracking-wide text-muted uppercase" }, () => STRINGS.problems),
      this.place,
      this.close,
    ),
    this.list,
  );
  /** The chosen entry; it goes along with the selected Node. */
  chosen = 0;
  private total = 0;
  private selected: NodeId | null = null;
  /** What was last scrolled to: else the place the user scrolled to stays. */
  private shown = -1;

  constructor(private readonly problems: (from: number, to: number) => Problem[]) {
    this.list.addEventListener("scroll", () => this.element.offsetHeight && this.drawWindow());
  }

  /** The message of the chosen entry when its end is not seen, else nothing. */
  get cut(): string {
    const message = this.list.querySelector("[aria-selected=true] > .truncate");
    return message && message.scrollWidth > message.clientWidth ? message.textContent! : "";
  }

  /** Whole entries in the window. */
  get page(): number {
    return Math.max(1, Math.floor(this.list.clientHeight / ROW));
  }

  show(shown: boolean): void {
    this.element.hidden = !shown;
    // Hidden, it goes back to its top.
    if (!shown) this.shown = -1;
  }

  /** `current`: the first entry of the selected Node. */
  draw(total: number, current: number | null, selected: NodeId | null): void {
    if (this.element.hidden) return;
    // A Node can have two: then the chosen one stays.
    if (this.problems(this.chosen, this.chosen + 1)[0]?.node !== selected) this.chosen = current ?? this.chosen;
    this.chosen = Math.min(this.chosen, total - 1);
    this.total = total;
    this.selected = selected;
    this.place.textContent = `${this.chosen + 1}/${total}`;
    this.space.style.height = `${Math.min(total * ROW, HIGHEST)}px`;
    if (this.shown !== this.chosen) {
      this.shown = this.chosen;
      const height = this.list.clientHeight;
      const top = Math.min(Math.max(this.top, (this.chosen + 1) * ROW - height), this.chosen * ROW);
      this.list.scrollTop = top / this.scale;
    }
    this.drawWindow();
  }

  /** As in the tree: a browser does not draw an element as high as very many rows. */
  private get scale(): number {
    const { clientHeight } = this.list;
    const shown = this.space.offsetHeight - clientHeight;
    return shown > 0 ? Math.max(1, (this.total * ROW - clientHeight) / shown) : 1;
  }

  /** Pixels above the window, if the element were as high as all entries. */
  private get top(): number {
    return this.list.scrollTop * this.scale;
  }

  private drawWindow(): void {
    const { scrollTop, clientHeight } = this.list;
    const { top } = this;
    const first = Math.max(0, Math.floor(top / ROW) - 10);
    const entries = this.problems(first, first + Math.ceil(clientHeight / ROW) + 20);
    this.layer.style.top = `${scrollTop - (top - first * ROW)}px`;
    this.layer.replaceChildren(...entries.map(({ node, severity, message, has_fix }, index) => {
      const at = first + index;
      return el(
        "div",
        {
          role: "option",
          id: `problem-${at}`,
          "data-problem": at,
          "aria-selected": String(at === this.chosen && node === this.selected),
          class:
            "flex h-5 cursor-default items-center gap-1 rounded-control px-1 text-label text-text select-none hover:bg-hover aria-selected:bg-selected -outline-offset-2 outline-accent group-focus-visible/problems:aria-selected:outline-2",
        },
        problemMark(severity),
        el("span", { class: "truncate" }, message),
        ...(has_fix ? [fixButton()] : []),
      );
    }));
    this.list.setAttribute("aria-activedescendant", `problem-${this.chosen}`);
  }
}
