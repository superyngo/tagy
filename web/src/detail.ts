// The Detail panel: all of the selected Node.

import { el } from "./dom.ts";
import { STRINGS } from "./strings.ts";
import type { Detail } from "./types.ts";

export function drawDetail(detail: Detail): HTMLElement[] {
  const { body, trailing_comment } = detail;
  const shown = "Element" in body
    ? [field(STRINGS.tag, body.Element.tag), ...body.Element.attributes.map(([name, value]) => field(name, value))]
    : [text("Declaration" in body ? body.Declaration.body : "Text" in body ? body.Text.content : body.Comment.content)];
  if (trailing_comment) {
    shown.push(
      el("div", { class: "truncate px-1 py-0.5 font-mono text-label text-dim" }, `<!--${trailing_comment.content}-->`),
    );
  }
  return shown;
}

function field(name: string, value: string): HTMLElement {
  return el(
    "div",
    { class: "flex items-center gap-2 px-1 py-0.5 text-label" },
    el("span", { class: "w-16 shrink-0 truncate text-muted" }, name),
    el("span", { class: "truncate font-mono text-text" }, value),
  );
}

function text(content: string): HTMLElement {
  return el("div", { class: "px-1 py-0.5 text-body wrap-anywhere whitespace-pre-wrap text-text" }, content);
}
