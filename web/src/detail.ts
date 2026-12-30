// The Detail panel: all of the selected Node.

import { el, MENU } from "./dom.ts";
import { STRINGS } from "./strings.ts";
import type { Detail } from "./types.ts";

/** What can be chosen in it: the tag or the whole text, an Attribute by its name, a new one, the Trailing comment. */
export type Part = "content" | `=${string}` | "add" | "comment";

export function partsOf({ body, trailing_comment }: Detail): Part[] {
  const parts: Part[] = ["content"];
  if ("Element" in body) parts.push(...body.Element.attributes.map(([name]) => `=${name}` as const), "add");
  if (trailing_comment) parts.push("comment");
  return parts;
}

/** `field` stands in place of its part. `fixedNames`: a name cannot be edited. */
export function drawDetail(
  detail: Detail,
  chosen: number,
  field: { part: Part; element: HTMLElement } | null,
  fixedNames: boolean,
): HTMLElement[] {
  return partsOf(detail).map((part, index) => {
    if (part === field?.part) return field.element;
    const element = drawPart(part, detail, fixedNames);
    element.id = `part-${index}`;
    element.dataset.part = part;
    element.setAttribute("role", "option");
    element.setAttribute("aria-selected", String(index === chosen));
    element.className +=
      " group/part rounded-control -outline-offset-2 outline-accent group-focus-visible/detail:aria-selected:outline-2";
    return element;
  });
}

function drawPart(part: Part, { body, trailing_comment }: Detail, fixedNames: boolean): HTMLElement {
  if (part === "comment") {
    return el(
      "div",
      { class: "flex items-center px-1 py-0.5 text-label" },
      el(
        "span",
        { class: "flex-1 cursor-text truncate font-mono text-dim", "data-value": true },
        `<!--${trailing_comment!.content}-->`,
      ),
      menuMark(),
    );
  }
  if (part === "add") {
    return el("div", {
      class: "border border-dashed border-border px-1 py-0.5 text-label text-dim hover:bg-hover",
      "data-value": true,
    }, STRINGS.addAttribute);
  }
  if (!("Element" in body)) {
    const content = "Declaration" in body
      ? body.Declaration.body
      : "Text" in body
      ? body.Text.content
      : body.Comment.content;
    return el("div", {
      class: "min-h-6 cursor-text px-1 py-0.5 text-body wrap-anywhere whitespace-pre-wrap text-text",
      "data-value": true,
    }, content);
  }
  const { tag, attributes } = body.Element;
  if (part === "content") return row(STRINGS.tag, false, tag);
  const name = part.slice(1);
  return row(name, !fixedNames, attributes.find(([each]) => each === name)![1], menuMark());
}

function row(name: string, canRename: boolean, value: string, ...end: HTMLElement[]): HTMLElement {
  return el(
    "div",
    { class: "flex items-center gap-2 px-1 py-0.5 text-label" },
    el(
      "span",
      canRename
        ? { class: "w-16 shrink-0 cursor-text truncate text-muted", "data-name": true }
        : { class: "w-16 shrink-0 truncate text-muted" },
      name,
    ),
    el("span", { class: "min-h-4 flex-1 cursor-text truncate font-mono text-text", "data-value": true }, value),
    ...end,
  );
}

const menuMark = () =>
  el("span", {
    "data-menu": "⋮",
    "aria-hidden": "true",
    class: `${MENU} group-hover/part:visible group-focus/detail:group-aria-selected/part:visible`,
  });
