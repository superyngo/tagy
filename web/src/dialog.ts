// Questions and messages in front of the page.

import { button, el } from "./dom.ts";
import { KEYS, STRINGS } from "./strings.ts";

const BOX =
  "m-auto rounded-panel border border-border bg-surface p-3 font-sans text-text shadow-menu backdrop:bg-panel/70";
const OUTLINE = "outline-offset-1 outline-accent focus-visible:outline-2";

/**
 * Gives the number of the button pressed; `Esc` is the first. The last one has the focus, so that
 * `Enter` presses it. With `unasked`, nobody waits for the dialog: a key meant for something else
 * must not answer it, so no button has the focus and `Esc` does nothing.
 */
export function ask(
  title: string,
  text: string,
  buttons: string[],
  { unasked = false } = {},
): Promise<number> {
  const before = document.activeElement;
  const labels = buttons.map((label, index) => button(label, index === buttons.length - 1 ? "primary" : "secondary"));
  const dialog = el(
    "dialog",
    { class: `w-72 max-w-[92vw] ${BOX} ${OUTLINE}`, "aria-label": title, tabindex: -1 },
    el("div", { class: "text-label font-semibold" }, title),
    el("p", { class: "mt-1 max-h-[60vh] overflow-auto text-label wrap-anywhere text-muted" }, text),
    el("div", { class: "mt-3 flex flex-wrap justify-end gap-2" }, ...labels),
  );
  document.body.append(dialog);
  return new Promise((resolve) => {
    const answer = (index: number) => {
      dialog.close();
      dialog.remove();
      if (before instanceof HTMLElement) before.focus();
      resolve(index);
    };
    labels.forEach((label, index) => label.addEventListener("click", () => answer(index)));
    dialog.addEventListener("cancel", (event) => event.preventDefault());
    dialog.addEventListener("keydown", (event) => {
      // Keys of the page are not for a dialog.
      event.stopPropagation();
      if (event.key !== "Escape") return;
      event.preventDefault();
      if (!unasked) answer(0);
    });
    dialog.showModal();
    (unasked ? dialog : labels.at(-1)!).focus();
  });
}

/** The list of all keys; `?` or `Esc` closes it. */
export function showKeys(): void {
  const before = document.activeElement;
  const close = button(STRINGS.close, "primary");
  const dialog = el(
    "dialog",
    { class: `w-104 max-w-[92vw] ${BOX}`, "aria-label": STRINGS.keys },
    el("div", { class: "text-label font-semibold" }, STRINGS.keys),
    el(
      "div",
      { class: `mt-1 max-h-[70vh] overflow-auto ${OUTLINE}`, tabindex: 0 },
      ...KEYS.map(([key, does]) =>
        el(
          "div",
          { class: "flex gap-2 text-label" },
          el("span", { class: "w-44 shrink-0 font-mono text-muted" }, key),
          el("span", {}, does),
        )
      ),
    ),
    el("div", { class: "mt-3 flex justify-end" }, close),
  );
  document.body.append(dialog);
  // Not in the `close` event: it comes later, maybe after the next key.
  const end = () => {
    dialog.close();
    dialog.remove();
    if (before instanceof HTMLElement) before.focus();
  };
  close.addEventListener("click", end);
  dialog.addEventListener("cancel", (event) => event.preventDefault());
  dialog.addEventListener("keydown", (event) => {
    event.stopPropagation();
    if (event.key !== "?" && event.key !== "Escape") return;
    event.preventDefault();
    end();
  });
  dialog.showModal();
}
