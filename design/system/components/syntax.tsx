import type { Markup } from "@design/jsx/jsx-runtime";

export type Kind =
  | "tag"
  | "name"
  | "value"
  | "mark"
  | "comment"
  | "declaration"
  | "heading"
  | "text"
  | "found"
  | "problem";
export type Palette = "a" | "b" | "c" | "terminal" | "now";
export type Part = [kind: Kind, text: string];

const FOUND = "font-semibold text-accent underline";
const QUIET = {
  mark: "text-muted",
  comment: "text-muted italic",
  declaration: "text-muted",
  text: "",
  found: FOUND,
  problem: "text-error",
};

const STYLE: Record<Palette, Record<Kind, string>> = {
  a: {
    ...QUIET,
    tag: "text-syntax-a-tag",
    name: "text-syntax-a-name",
    value: "text-syntax-a-value",
    heading: "font-semibold text-syntax-a-tag",
  },
  b: {
    ...QUIET,
    tag: "text-syntax-b-tag",
    name: "text-syntax-b-name",
    value: "text-syntax-b-value",
    heading: "font-semibold text-syntax-b-tag",
  },
  c: { ...QUIET, tag: "", name: "text-muted", value: "text-syntax-a-value", heading: "font-semibold" },
  terminal: {
    ...QUIET,
    mark: "text-dim",
    comment: "text-dim italic",
    declaration: "text-dim",
    tag: "text-terminal-blue",
    name: "",
    value: "text-terminal-green",
    heading: "font-semibold text-terminal-blue",
  },
  now: {
    tag: "",
    name: "",
    value: "",
    mark: "",
    comment: "text-dim",
    declaration: "text-muted",
    heading: "",
    text: "",
    found: FOUND,
    problem: "text-error",
  },
};

/// Text in the colors of its syntax. Letters the search found keep their own look above it.
export function Colored(props: { parts: Part[]; palette: Palette }): Markup {
  const part = ([kind, text]: Part) => <span class={STYLE[props.palette][kind]}>{text}</span>;
  return <>{props.parts.map(part)}</>;
}

/// The parts of a line of XML or HTML; enough for the lines of a design page.
export function markup(line: string): Part[] {
  const parts: Part[] = [];
  const pieces = line.matchAll(/(<!--.*?-->)|(<[?!][^>]*>)|(<\/?)([\w:-]+)([^>]*?)(\/?>)|([^<]+)/g);
  for (const [, comment, declaration, open, tag, attributes, close, text] of pieces) {
    if (comment) parts.push(["comment", comment]);
    else if (declaration) parts.push(["declaration", declaration]);
    else if (text) parts.push(["text", text]);
    else {
      parts.push(["mark", open], ["tag", tag]);
      for (const [, space, name, equals, value] of attributes.matchAll(/(\s+)([\w:-]+)(=)("[^"]*")/g)) {
        parts.push(["text", space], ["name", name], ["mark", equals], ["value", value]);
      }
      parts.push(["mark", close]);
    }
  }
  return parts;
}
