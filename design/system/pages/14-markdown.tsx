import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import {
  AppWindow,
  Breadcrumb,
  DetailField,
  Region,
  SearchBar,
  type Severity,
  TreeButtons,
  TreeRow,
} from "../components/shell.tsx";
import { Terminal, TerminalLine } from "../components/terminal.tsx";
import { Header, StatusRow } from "../components/web.tsx";

type Line = {
  depth: number;
  label: string;
  /// The start of the text inside; only a closed row has it.
  text?: string;
  open?: boolean;
  /// Neither open nor closed: nothing is inside.
  leaf?: boolean;
  severity?: Severity;
};

const LINES: Line[] = [
  { depth: 0, label: '<heading level="1">', text: "Weekend in the hills" },
  {
    depth: 0,
    label: "<paragraph>",
    text: "We take the early train on Saturday and walk up to the hut before lunch. Bring boots.",
  },
  { depth: 0, label: '<heading level="3">', text: "Before we go", severity: "info" },
  { depth: 0, label: '<list type="bullet" tight="true">', open: true },
  { depth: 1, label: '<item completed="true">', text: "Book the hut" },
  { depth: 1, label: '<item completed="false">', text: "Look at the weather on Friday evening" },
  { depth: 0, label: '<code_block info="sh">', text: "curl wttr.in/Jiaoxi" },
  { depth: 0, label: "<block_quote>", text: "The path is closed after heavy rain. Ask at the station first." },
  { depth: 0, label: "<thematic_break>", leaf: true },
];

const CHOSEN = 1;

function Lines(props: { plain?: boolean }): Markup {
  return (
    <>
      <SearchBar query="" matchIndex={0} matchCount={0} />
      {LINES.map((line, index) => (
        <TreeRow
          depth={line.depth}
          label={line.label}
          preview={props.plain ? undefined : line.text}
          state={index === CHOSEN ? "selected" : "default"}
          disclosure={line.leaf ? undefined : line.open ? "expanded" : "collapsed"}
          severity={line.severity}
          menu={index === CHOSEN}
        />
      ))}
    </>
  );
}

function Detail(): Markup {
  return (
    <Region title="Detail panel">
      <DetailField name="tag" value="paragraph" />
    </Region>
  );
}

function Wide(props: { plain?: boolean }): Markup {
  return (
    <AppWindow width={560} height={340}>
      <Header file="trip.md" view="tree" />
      <Breadcrumb path={["paragraph"]} />
      <div class="flex min-h-0 flex-1">
        <Region title="Document tree" end={<TreeButtons />} grow>
          <Lines plain={props.plain} />
        </Region>
        <div class="w-36 shrink-0 border-l border-border">
          <Detail />
        </div>
      </div>
      <StatusRow problems={1} worst="info" />
    </AppWindow>
  );
}

function Phone(props: { plain?: boolean }): Markup {
  return (
    <AppWindow width={360} height={420}>
      <Header file="trip.md" view="tree" />
      <Breadcrumb path={["paragraph"]} />
      <Region title="Document tree" end={<TreeButtons />} grow>
        <Lines plain={props.plain} />
      </Region>
      <div class="h-24 shrink-0 border-t border-border">
        <Detail />
      </div>
      <StatusRow problems={1} worst="info" />
    </AppWindow>
  );
}

const TERMINAL_WIDTH = 66;

/// `text` in `width` letters, with a sign where it is cut.
function fit(text: string, width: number): string {
  return text.length > width ? `${text.slice(0, width - 1)}…` : text.padEnd(width);
}

function terminalRow(line: Line, plain: boolean, selected: boolean): Markup {
  const sign = line.leaf ? " " : line.open ? "▾" : "▸";
  const tag = ` ${"  ".repeat(line.depth)}${sign} ${line.severity ? "● " : ""}${line.label}`;
  const text = plain || !line.text ? "" : ` ${line.text}`;
  return <TerminalLine text={tag} dim={fit(text, TERMINAL_WIDTH - tag.length)} selected={selected} />;
}

function InTerminal(props: { plain?: boolean }): Markup {
  return (
    <Terminal columns={TERMINAL_WIDTH}>
      <TerminalLine text=" trip.md" />
      <TerminalLine text=" paragraph" />
      <TerminalLine text=" DOCUMENT TREE" bold />
      {LINES.map((line, index) => terminalRow(line, props.plain ?? false, index === CHOSEN))}
    </Terminal>
  );
}

export default function MarkdownPage(): Markup {
  return (
    <Page
      title="Markdown — the text of closed rows"
      subtitle="A closed Element of a Markdown file shows the beginning of the text inside it, behind its tag and paler. Only for Markdown."
    >
      <Section
        title="Wide window"
        description="The text stands without marks such as ** and in one line. It is cut where the row ends."
      >
        <Row columns={2}>
          <Figure
            title="With the text"
            caption="Only closed rows have it. An open one, as the list here, shows its text in the rows below."
          >
            <Wide />
          </Figure>
          <Figure title="Without, as for XML and HTML" caption="For comparison: which paragraph is which?">
            <Wide plain />
          </Figure>
        </Row>
      </Section>
      <Section title="Phone" description="360 px wide. The tag stays whole; the text gets what is left.">
        <Row columns={2}>
          <Figure title="With the text">
            <Phone />
          </Figure>
          <Figure title="Without">
            <Phone plain />
          </Figure>
        </Row>
      </Section>
      <Section
        title="Terminal"
        description="The text has the pale color of comments. The chosen row has one color, as now."
      >
        <Row columns={2}>
          <Figure title="With the text">
            <InTerminal />
          </Figure>
          <Figure title="Without">
            <InTerminal plain />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
