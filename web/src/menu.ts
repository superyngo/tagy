// A menu of what can be done, at the pointer or at its button.

import { el } from "./dom.ts";

export interface Item {
  label: string;
  /** The key that does the same without the menu; it works in the menu too. */
  key: string;
  /** Why it cannot be chosen now. */
  off?: string | null;
  act(): void;
}

let menu: { element: HTMLElement; owner: string; close(): void } | null = null;
/** Whose menu the press that is going on has closed: its button shall not open it again. */
let justClosed: string | null = null;

/** `owner` says whose menu it is. `tell` gets the reason when an entry that is off is chosen. */
export function showMenu(
  owner: string,
  groups: Item[][],
  { x, y }: { x: number; y: number },
  tell: (reason: string) => void,
): void {
  menu?.close();
  if (justClosed === owner) {
    justClosed = null;
    return;
  }
  const before = document.activeElement;
  const items: HTMLButtonElement[] = [];
  const element = el(
    "div",
    {
      role: "menu",
      class:
        "fixed z-20 max-h-[calc(100vh-8px)] w-52 max-w-[92vw] overflow-auto rounded-panel border border-border bg-surface p-1 font-sans shadow-menu",
    },
    ...groups.map((group, index) =>
      el(
        "div",
        { role: "group", class: index > 0 ? "mt-1 border-t border-border pt-1" : "" },
        ...group.map((item) => {
          const button = el(
            "button",
            {
              type: "button",
              role: "menuitem",
              tabindex: -1,
              "aria-disabled": String(Boolean(item.off)),
              title: item.off ?? "",
              class:
                "flex h-6 w-full items-center justify-between rounded-control px-2 text-label text-text -outline-offset-2 outline-accent hover:bg-hover focus-visible:bg-hover focus-visible:outline-2 aria-disabled:text-dim",
            },
            el("span", {}, item.label),
            el("span", { class: "font-mono text-caption text-muted" }, item.key),
          );
          button.addEventListener("click", () => {
            close();
            if (item.off) tell(item.off);
            else item.act();
          });
          items.push(button);
          return button;
        }),
      )
    ),
  );
  const keys = groups.flat().map(({ key }) => key);

  function close(): void {
    const focused = element.contains(document.activeElement);
    element.remove();
    menu = null;
    if (focused && before instanceof HTMLElement) before.focus();
  }

  element.addEventListener("contextmenu", (event) => event.preventDefault());
  element.addEventListener("keydown", (event) => {
    if (["Shift", "Control", "Alt", "Meta"].includes(event.key)) return;
    // A shortcut of the page or the browser: not for the menu.
    if (event.ctrlKey || event.metaKey || event.altKey) return close();
    event.stopPropagation();
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    const go = (to: number) => items[(to + items.length) % items.length].focus();
    if (event.key === "Escape" || event.key === "Tab") close();
    else if (event.key === "ArrowDown") go(at + 1);
    else if (event.key === "ArrowUp") go(at - 1);
    else if (event.key === "Home") go(0);
    else if (event.key === "End") go(-1);
    else if (event.key === "Enter" || event.key === " ") items[at]?.click();
    else if (event.key === "Delete" && keys.includes("d")) items[keys.indexOf("d")].click();
    else if (keys.includes(event.key)) items[keys.indexOf(event.key)].click();
    event.preventDefault();
  });

  document.body.append(element);
  const { offsetWidth, offsetHeight } = element;
  element.style.left = `${Math.max(4, Math.min(x, innerWidth - offsetWidth - 4))}px`;
  element.style.top = `${Math.max(4, Math.min(y, innerHeight - offsetHeight - 4))}px`;
  menu = { element, owner, close };
  items[0].focus();
}

const isOutside = (event: Event) => menu !== null && !menu.element.contains(event.target as Node);
addEventListener("pointerdown", (event) => {
  justClosed = null;
  if (!isOutside(event)) return;
  justClosed = event.button === 0 ? menu!.owner : null;
  menu!.close();
}, true);
addEventListener("wheel", (event) => {
  if (isOutside(event)) menu!.close();
}, { capture: true, passive: true });
addEventListener("resize", () => menu?.close());
addEventListener("blur", () => menu?.close());
