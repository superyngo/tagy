// Questions and messages in front of the page.

import { button, el, viewButton } from "./dom.ts";
import { KEYS, type Language, language, STRINGS } from "./strings.ts";

const BOX =
  "m-auto rounded-panel border border-border bg-surface p-3 font-sans text-text shadow-menu backdrop:bg-panel/70";
const OUTLINE = "outline-offset-1 outline-accent focus-visible:outline-2";

/** The date and the commit of this build; build.ts puts it here. */
declare const BUILD: string;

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

/** The list of all keys, the choice of the language, and which build this is; `?` or `Esc` closes it. */
export function showKeys(change: (language: Language) => void): void {
  const before = document.activeElement;
  const title = el("span", { class: "text-label font-semibold" });
  // Each by its own name, so that it is found on a page in the other one.
  const languages: [Language, HTMLButtonElement][] = [["en", viewButton("English")], ["zh-TW", viewButton("中文")]];
  const choice = el("span", {
    role: "group",
    class: "inline-flex shrink-0 overflow-hidden rounded-control border border-border text-label leading-5",
  }, ...languages.map(([, each]) => each));
  const list = el("div", { class: `mt-2 max-h-[70vh] overflow-auto ${OUTLINE}`, tabindex: 0 });
  const source = el("a", {
    href: "https://github.com/superyngo/tagy",
    target: "_blank",
    rel: "noopener",
    class: `rounded-control text-accent hover:underline ${OUTLINE}`,
  });
  const close = button("", "primary");
  const dialog = el(
    "dialog",
    { class: `w-104 max-w-[92vw] ${BOX}` },
    el("div", { class: "flex items-center justify-between gap-2" }, title, choice),
    list,
    el(
      "div",
      { class: "mt-3 flex items-end justify-between gap-2" },
      el("div", { class: "text-caption" }, source, el("div", { class: "mt-1 font-mono text-muted" }, BUILD)),
      close,
    ),
  );
  const write = () => {
    title.textContent = STRINGS.keys;
    dialog.setAttribute("aria-label", STRINGS.keys);
    choice.setAttribute("aria-label", STRINGS.language);
    close.textContent = STRINGS.close;
    source.textContent = STRINGS.source;
    for (const [name, each] of languages) {
      each.lang = name;
      each.setAttribute("aria-pressed", String(name === language));
      each.tabIndex = name === language ? 0 : -1;
    }
    const { scrollTop } = list;
    list.replaceChildren(...KEYS.map((each) =>
      el(
        "div",
        { class: "flex gap-2 text-label" },
        el("span", { class: "w-44 shrink-0 font-mono text-muted" }, each.key),
        el("span", {}, each[language]),
      )
    ));
    list.scrollTop = scrollTop;
  };
  const choose = (name: Language) => {
    if (name === language) return;
    change(name);
    write();
  };
  for (const [name, each] of languages) each.addEventListener("click", () => choose(name));
  write();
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
    const at = ["ArrowLeft", "ArrowRight"].indexOf(event.key);
    if (at !== -1 && choice.contains(event.target as Node)) {
      languages[at][1].focus();
      choose(languages[at][0]);
    } else if (event.key === "?" || event.key === "Escape") end();
    else return;
    event.preventDefault();
  });
  dialog.showModal();
  list.focus();
}
