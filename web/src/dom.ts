import { STRINGS } from "./strings.ts";
import type { Severity } from "./types.ts";

/** A function gives a text of the page in the language of the moment, and is asked again in the next one. */
type Words = string | (() => string);
type Attributes = Record<string, Words | number | boolean>;

const written: (() => void)[] = [];
/** Does it now and in each new language: only for what stays on the page for good. */
export function inEachLanguage(write: () => void): void {
  written.push(write);
  write();
}
export function rewrite(): void {
  for (const write of written) write();
}

/** An element. `true` gives an attribute without a value, `false` none. */
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attributes: Attributes,
  ...children: (Node | Words)[]
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (typeof value === "function") inEachLanguage(() => element.setAttribute(name, value()));
    else if (value !== false) element.setAttribute(name, value === true ? "" : String(value));
  }
  element.append(...children.map((child) => {
    if (typeof child !== "function") return child;
    const text = document.createTextNode("");
    inEachLanguage(() => text.data = child());
    return text;
  }));
  return element;
}

/** Off, a button stays in reach of the keyboard and says why it is off. */
export function setOff(button: HTMLElement, reason: string | null): void {
  button.setAttribute("aria-disabled", String(reason !== null));
  if (reason === null) button.removeAttribute("title");
  else button.title = reason;
}

const FOCUS = "outline-offset-1 outline-accent focus-visible:outline-2";

export function toolButton(label: Words): HTMLButtonElement {
  return el("button", {
    type: "button",
    class:
      `h-6 shrink-0 rounded-control px-2 text-label text-text hover:bg-hover aria-disabled:bg-transparent aria-disabled:text-dim ${FOCUS}`,
  }, label);
}

/** In a title row, which gets no higher. */
export function titleButton(label: Words, title: Words): HTMLButtonElement {
  return el("button", {
    type: "button",
    title,
    class:
      `-my-1.5 inline-flex h-5 shrink-0 items-center rounded-control px-1.5 font-semibold text-muted hover:bg-hover hover:text-text ${FOCUS}`,
  }, label);
}

/** Its picture is one line on a 24 grid; the row around it gets no higher. */
export function iconButton(label: Words, path: string): HTMLButtonElement {
  const button = el("button", {
    type: "button",
    title: label,
    "aria-label": label,
    class:
      `-my-1.5 inline-flex h-5 w-6 shrink-0 items-center justify-center rounded-control text-muted hover:bg-hover hover:text-text ${FOCUS}`,
  });
  const picture = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  const line = document.createElementNS("http://www.w3.org/2000/svg", "path");
  const drawn = { viewBox: "0 0 24 24", width: "14", height: "14", fill: "none", stroke: "currentColor" };
  const round = { "stroke-width": "2", "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" };
  for (const [name, value] of Object.entries({ ...drawn, ...round })) picture.setAttribute(name, value);
  line.setAttribute("d", path);
  picture.append(line);
  button.append(picture);
  return button;
}

export function button(label: Words, variant: "primary" | "secondary"): HTMLButtonElement {
  const style = variant === "primary" ? "bg-accent text-accent-ink" : "border border-border text-muted hover:bg-hover";
  return el("button", {
    type: "button",
    class: `h-7 shrink-0 rounded-control px-3 text-label font-semibold ${style} ${FOCUS}`,
  }, label);
}

const MARKS: Record<Severity, string> = { Info: "●", Warning: "▲", Error: "✖" };
const MARK_COLORS: Record<Severity, string> = { Info: "text-info", Warning: "text-warning", Error: "text-error" };
/** The sign says the same without color. */
export function problemMark(severity: Severity): HTMLElement {
  return el("span", {
    role: "img",
    "aria-label": STRINGS.severity[severity],
    class: `shrink-0 text-caption leading-none ${MARK_COLORS[severity]}`,
  }, MARKS[severity]);
}

/** The ⋮ of a row, not part of its text. */
export const MENU =
  "invisible ml-auto shrink-0 cursor-default rounded-control px-1 text-muted before:content-[attr(data-menu)] hover:bg-hover hover:text-text";

/** One of two views, beside the other. */
export function viewButton(label: Words): HTMLButtonElement {
  return el("button", {
    type: "button",
    "aria-pressed": "false",
    class:
      "px-2 text-muted -outline-offset-2 outline-accent focus-visible:outline-2 aria-disabled:text-dim aria-pressed:bg-selected aria-pressed:font-semibold aria-pressed:text-accent",
  }, label);
}

/** A switch of the view. */
export function chip(label: Words): HTMLButtonElement {
  return el("button", {
    type: "button",
    "aria-pressed": "false",
    class:
      `shrink-0 rounded-control border border-border px-1.5 py-1 text-micro font-semibold text-muted aria-pressed:border-accent aria-pressed:bg-selected aria-pressed:text-accent ${FOCUS}`,
  }, label);
}
