import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, RawLine, Region, type Severity, TreeRow } from "../components/shell.tsx";
import { Colored, markup, type Palette, type Part } from "../components/syntax.tsx";
import { Terminal, TerminalLine } from "../components/terminal.tsx";

type Line = {
  depth: number;
  parts: Part[];
  open?: boolean;
  closed?: boolean;
  preview?: string;
  severity?: Severity;
  chosen?: boolean;
};

const TREE: Line[] = [
  { depth: 0, parts: markup('<?xml version="1.0" encoding="UTF-8"?>') },
  { depth: 0, parts: markup("<!-- a small example -->") },
  { depth: 0, parts: markup("<catalog>"), open: true },
  { depth: 1, parts: markup('<book id="b1" lang="en">'), open: true, chosen: true },
  { depth: 2, parts: markup("<title>"), open: true },
  { depth: 3, parts: [["text", "The "], ["found", "Tree"], ["text", " of Tags"]] },
  { depth: 2, parts: markup('<price currency="USD">'), closed: true },
  { depth: 1, parts: markup('<book id="b1" lang="zh">'), closed: true, severity: "error" },
];

const XML: Part[][] = [
  '<?xml version="1.0" encoding="UTF-8"?>',
  "<!-- a small example -->",
  "<catalog>",
  '  <book id="b1" lang="en">',
  "    <title>The Tree of Tags</title>",
  '    <price currency="USD">12.50</price>',
  "    <empty/>",
  "  </book>",
  "</catalog>",
].map(markup);
const CHOSEN_LINE = 5;

const MARKDOWN: Part[][] = [
  [["mark", "# "], ["heading", "Weekend in the hills"]],
  [],
  [["text", "Take the "], ["mark", "**"], ["text", "early"], ["mark", "**"], ["text", " train, see the "]],
  [["mark", "["], ["text", "plan"], ["mark", "]("], ["value", "https://example.org"], ["mark", ")"], ["text", "."]],
  [],
  [["mark", "- [x] "], ["text", "Book the hut"]],
  [["mark", "> "], ["text", "Ask at the station first."]],
  [],
  [["mark", "```"], ["name", "sh"]],
  [["value", "curl wttr.in/Jiaoxi"]],
  [["mark", "```"]],
];

const WIDTH = 344;

function Tree(props: { palette: Palette }): Markup {
  return (
    <AppWindow width={WIDTH} height={200}>
      <Region title="Document tree" grow>
        {TREE.map((line) => (
          <TreeRow
            depth={line.depth}
            label={<Colored parts={line.parts} palette={props.palette} />}
            state={line.chosen ? "selected" : "default"}
            disclosure={line.open ? "expanded" : line.closed ? "collapsed" : undefined}
            severity={line.severity}
          />
        ))}
      </Region>
    </AppWindow>
  );
}

function Raw(props: { palette: Palette; lines: Part[][]; chosen?: number }): Markup {
  return (
    <AppWindow width={WIDTH} height={props.lines.length * 18 + 36}>
      <Region title="Raw pane" grow>
        {props.lines.map((parts, index) => (
          <RawLine
            text={parts.length ? <Colored parts={parts} palette={props.palette} /> : " "}
            highlight={index === props.chosen}
          />
        ))}
      </Region>
    </AppWindow>
  );
}

function InTerminal(props: { palette: Palette; tree?: boolean }): Markup {
  const line = (parts: Part[]) => <TerminalLine text={<Colored parts={parts} palette={props.palette} />} />;
  return (
    <Terminal columns={44}>
      {props.tree
        ? TREE.map((line) => {
          const parts: Part[] = [
            ["text", ` ${"  ".repeat(line.depth)}${line.open ? "▾" : line.closed ? "▸" : " "} `],
            [line.severity ? "problem" : "text", line.severity ? "✖ " : ""],
            ...line.parts,
          ];
          const all = parts.map(([, text]) => text).join("");
          return (
            <TerminalLine
              text={line.chosen ? all : <Colored parts={parts} palette={props.palette} />}
              selected={line.chosen}
            />
          );
        })
        : MARKDOWN.map(line)}
    </Terminal>
  );
}

export default function SyntaxColors(): Markup {
  return (
    <Page
      title="Syntax colors"
      subtitle="Tags, names, values and marks have their own colors, in the tree and in the text."
    >
      <Section
        title="Web page"
        description="The chosen row keeps its background, a found text its look, a Problem its sign. The colors have a contrast of 5 or more on each background."
      >
        <Row columns={3}>
          <Figure title="Tree" caption="Blue tags, grey names, green values: far from the red and yellow of Problems.">
            <Tree palette="web" />
          </Figure>
          <Figure title="Text: XML and HTML" caption="The same colors as in the tree.">
            <Raw palette="web" lines={XML} chosen={CHOSEN_LINE} />
          </Figure>
          <Figure
            title="Text: Markdown"
            caption="A heading is a tag, code and an address are values, marks are paler. The text itself stays white."
          >
            <Raw palette="web" lines={MARKDOWN} />
          </Figure>
        </Row>
      </Section>
      <Section title="Terminal" description="It has only its own colors: blue tags, green values.">
        <Row columns={3}>
          <Figure
            title="Tree"
            caption="The exact blue and green come from the theme of the terminal. The chosen row has one color. With NO_COLOR nothing is colored."
          >
            <InTerminal palette="terminal" tree />
          </Figure>
          <Figure title="Text: Markdown">
            <InTerminal palette="terminal" />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
