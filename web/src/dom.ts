type Attributes = Record<string, string | number | boolean>;

/** An element. `true` gives an attribute without a value, `false` none. */
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attributes: Attributes,
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (value !== false) element.setAttribute(name, value === true ? "" : String(value));
  }
  element.append(...children);
  return element;
}

/** Off, a button stays in reach of the keyboard and says why it is off. */
export function setOff(button: HTMLElement, reason: string | null): void {
  button.setAttribute("aria-disabled", String(reason !== null));
  if (reason === null) button.removeAttribute("title");
  else button.title = reason;
}

const FOCUS = "outline-offset-1 outline-accent focus-visible:outline-2";

export function toolButton(label: string): HTMLButtonElement {
  return el("button", {
    type: "button",
    class:
      `h-6 shrink-0 rounded-control px-2 text-label text-text hover:bg-hover aria-disabled:bg-transparent aria-disabled:text-dim ${FOCUS}`,
  }, label);
}

export function button(label: string, variant: "primary" | "secondary"): HTMLButtonElement {
  const style = variant === "primary" ? "bg-accent text-accent-ink" : "border border-border text-muted hover:bg-hover";
  return el("button", {
    type: "button",
    class: `h-7 shrink-0 rounded-control px-3 text-label font-semibold ${style} ${FOCUS}`,
  }, label);
}

/** The ⋮ of a row, not part of its text. */
export const MENU =
  "invisible ml-auto shrink-0 cursor-default rounded-control px-1 text-muted before:content-[attr(data-menu)] hover:bg-hover hover:text-text";

/** One of two views, beside the other. */
export function viewButton(label: string): HTMLButtonElement {
  return el("button", {
    type: "button",
    "aria-pressed": "false",
    class:
      "px-2 text-muted -outline-offset-2 outline-accent focus-visible:outline-2 aria-disabled:text-dim aria-pressed:bg-selected aria-pressed:font-semibold aria-pressed:text-accent",
  }, label);
}

/** A switch of the view. */
export function chip(label: string): HTMLButtonElement {
  return el("button", {
    type: "button",
    "aria-pressed": "false",
    class:
      `shrink-0 rounded-control border border-border px-1.5 py-1 text-micro font-semibold text-muted aria-pressed:border-accent aria-pressed:bg-selected aria-pressed:text-accent ${FOCUS}`,
  }, label);
}
