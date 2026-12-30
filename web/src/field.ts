// The box the user types in: what it edits, its keys, its line endings.

import { button, chip, el } from "./dom.ts";
import { STRINGS } from "./strings.ts";
import type { InsertPosition, Intent, NodeId } from "./types.ts";

/** What the typed text becomes. */
export type Target =
  | "Tag"
  | "Text"
  | "Comment"
  | "Declaration"
  /** The name of an Attribute that does not exist yet; its value is next. */
  | "NewName"
  | "Wrap"
  /** The value of the Attribute with this name. */
  | { Value: string }
  /** Another name for this Attribute. */
  | { Name: string }
  | { Insert: InsertPosition };

interface Options {
  target: Target;
  /** The Node to change. */
  id: NodeId;
  content: string;
  /** For a name: the value, which stays in view beside it. */
  value?: string;
  /** Whether the file ends its lines with CRLF. */
  crlf: boolean;
  /** An Attribute that is not there yet. */
  isNew?: boolean;
  /** For an insert or a wrap: the Node, and whether something can go inside. */
  node?: { name: string; isElement: boolean };
  submit(): void;
  cancel(): void;
}

export class Field {
  readonly element: HTMLElement;
  readonly id: NodeId;
  readonly isNew: boolean;
  private place: Target;
  private readonly area: HTMLTextAreaElement;
  private readonly error = el("div", { role: "alert", class: "flex gap-2 px-1 py-0.5 text-label", hidden: true });
  private readonly places: [InsertPosition, HTMLButtonElement][] = [];
  private readonly content: string;
  private readonly crlf: boolean;

  constructor({ target, id, content, value = "", crlf, isNew = false, node, submit, cancel }: Options) {
    this.place = target;
    this.id = id;
    this.isNew = isNew;
    this.content = content;
    // New lines end like those already there, or else as in the file.
    this.crlf = content.includes("\r\n") || (crlf && !content.includes("\n"));
    const label = labelOf(target);
    this.area = el("textarea", {
      rows: 1,
      "aria-label": label || STRINGS.text,
      autocomplete: "off",
      autocapitalize: "off",
      spellcheck: "false",
      class:
        `block max-h-[50vh] w-full min-w-0 resize-none rounded-control border border-accent bg-panel px-1 font-mono text-body text-text outline-offset-1 outline-accent focus-visible:outline-2 ${
          this.isInsert ? "min-h-16" : ""
        }`,
    });
    this.area.value = content;

    if (node) {
      const heading = el("div", { class: "flex flex-wrap items-center gap-1 px-1 py-1 text-label text-muted" });
      const name = el("span", { class: "min-w-0 truncate font-mono text-text" }, node.name);
      if (this.isInsert) {
        for (const place of ["After", "Inside", "Before"] as const) {
          if (place === "Inside" && !node.isElement) continue;
          const choice = chip(STRINGS[place]);
          onPress(choice, () => this.choose(place));
          this.places.push([place, choice]);
        }
        heading.append(STRINGS.insert, ...this.places.map(([, choice]) => choice), name);
        this.choose((target as { Insert: InsertPosition }).Insert);
      } else {
        heading.append(STRINGS.wrap, name, STRINGS.wrapIn);
      }
      const [no, yes] = [button(STRINGS.cancel, "secondary"), button(heading.firstChild!.textContent!, "primary")];
      onPress(no, cancel);
      onPress(yes, submit);
      this.element = el(
        "div",
        {},
        heading,
        el("div", { class: "p-1" }, this.area),
        this.error,
        el("div", { class: "flex justify-end gap-2 p-1" }, no, yes),
      );
    } else if (this.isName) {
      const beside = el("span", { class: "min-w-0 flex-1 truncate pt-0.5 font-mono text-text" }, value);
      // The text field keeps the focus.
      beside.addEventListener("mousedown", (event) => event.preventDefault());
      this.element = el(
        "div",
        {},
        el(
          "div",
          { class: "flex items-start gap-2 px-1 py-0.5 text-label" },
          el("div", { class: "w-1/2 shrink-0" }, this.area),
          beside,
        ),
        this.error,
      );
    } else {
      this.element = el(
        "div",
        {},
        el(
          "div",
          { class: "flex items-start gap-2 px-1 py-0.5 text-label" },
          ...(label ? [el("span", { class: "w-16 shrink-0 truncate pt-0.5 text-muted" }, label)] : []),
          this.area,
        ),
        this.error,
      );
    }

    this.area.addEventListener("input", () => {
      this.error.hidden = true;
      this.fit();
    });
    new ResizeObserver(() => this.fit()).observe(this.area);
    this.element.addEventListener("keydown", (event) => {
      if (event.isComposing || event.keyCode === 229) return;
      const typing = event.target === this.area;
      if (event.key === "Escape") cancel();
      else if (!typing) return;
      else if (event.key === "Enter" && event.shiftKey) {
        // The browser's own new line, except in a name.
        if (!this.oneLine) return;
      } else if (event.key === "Enter" && event.altKey) {
        // Unlike a change of `value`, this can be undone.
        if (!this.oneLine) document.execCommand("insertText", false, "\n");
      } else if (event.key === "Enter") submit();
      else if (event.key === "Tab" && !event.shiftKey && this.isInsert) this.next();
      else if (event.key === "Tab" && !event.shiftKey && !node) submit();
      else return;
      event.preventDefault();
    });
  }

  get target(): Target {
    return this.place;
  }

  get isInsert(): boolean {
    return typeof this.place === "object" && "Insert" in this.place;
  }

  /** The name of an Attribute: it stands in the place of the name. */
  private get isName(): boolean {
    return this.place === "NewName" || (typeof this.place === "object" && "Name" in this.place);
  }

  private get oneLine(): boolean {
    return this.place === "Tag" || this.place === "Wrap" || this.isName;
  }

  get changed(): boolean {
    return this.area.value !== lines(this.content);
  }

  /** What is typed; line ends that were not touched stay as they were. */
  get text(): string {
    return withLineEnds(this.content, this.area.value, this.crlf ? "\r\n" : "\n");
  }

  get intent(): Intent {
    const { place, id, text } = this;
    switch (place) {
      case "Tag":
        return { RenameTag: [id, text] };
      case "Text":
        return { EditText: [id, text] };
      case "Comment":
        return { EditComment: [id, text] };
      case "Declaration":
        return { EditDeclaration: [id, text] };
      case "Wrap":
        return { Wrap: [id, text] };
      // Its value comes first; the page never sends this one.
      case "NewName":
        return { SetAttribute: [id, text, ""] };
    }
    if ("Value" in place) return { SetAttribute: [id, place.Value, text] };
    if ("Name" in place) return { RenameAttribute: [id, place.Name, text] };
    return { InsertNode: [id, place.Insert, text] };
  }

  focus(): void {
    this.fit();
    this.area.focus();
  }

  focusAtEnd(): void {
    this.focus();
    this.area.setSelectionRange(this.area.value.length, this.area.value.length);
    this.area.scrollTop = this.area.scrollHeight;
  }

  /** The reason goes below; what was typed stays. */
  refuse(reason: string): void {
    this.error.replaceChildren(
      el("span", { class: "shrink-0 text-caption text-error" }, "✖"),
      el("span", { class: "min-w-0 wrap-anywhere text-text" }, reason),
    );
    this.error.hidden = false;
    this.error.scrollIntoView({ block: "nearest" });
  }

  private choose(place: InsertPosition): void {
    this.place = { Insert: place };
    this.error.hidden = true;
    for (const [each, choice] of this.places) choice.setAttribute("aria-pressed", String(each === place));
  }

  private next(): void {
    const at = this.places.findIndex(([, choice]) => choice.getAttribute("aria-pressed") === "true");
    this.choose(this.places[(at + 1) % this.places.length][0]);
  }

  private fit(): void {
    const { scrollTop } = this.area;
    this.area.style.height = "auto";
    this.area.style.height = `${this.area.scrollHeight + 2}px`;
    this.area.scrollTop = scrollTop;
  }
}

function labelOf(target: Target): string {
  if (target === "Tag" || target === "Wrap") return STRINGS.tag;
  if (target === "NewName") return STRINGS.name;
  if (typeof target === "string") return "";
  return "Value" in target ? target.Value : "Name" in target ? STRINGS.name : "";
}

/** The text field keeps the focus. */
function onPress(button: HTMLElement, action: () => void): void {
  button.addEventListener("mousedown", (event) => event.preventDefault());
  button.addEventListener("click", action);
}

/** As a `<textarea>` gives it: every line end is `\n`. */
const lines = (text: string) => text.replace(/\r\n?/g, "\n");

/**
 * `typed` has only `\n`. Outside the part that differs from `before`, its line ends are those of
 * `before`; inside, they are `end`.
 */
export function withLineEnds(before: string, typed: string, end: string): string {
  const old = lines(before);
  const most = Math.min(old.length, typed.length);
  let start = 0;
  while (start < most && old[start] === typed[start]) start++;
  let after = 0;
  while (after < most - start && old.at(-1 - after) === typed.at(-1 - after)) after++;
  return before.slice(0, place(before, start)) +
    typed.slice(start, typed.length - after).replaceAll("\n", end) +
    before.slice(place(before, old.length - after));
}

/** Where the character `at` of `lines(text)` is in `text`. */
function place(text: string, at: number): number {
  let extra = 0;
  for (let next = text.indexOf("\r\n"); next !== -1 && next - extra < at; next = text.indexOf("\r\n", next + 2)) {
    extra++;
  }
  return at + extra;
}
