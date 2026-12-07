import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import {
  DetailField,
  GhostRow,
  ProblemRow,
  RawLine,
  Refusal,
  SearchBar,
  SEVERITIES,
  SeverityMark,
  TextPanel,
  TrailingComment,
  TreeRow,
} from "../components/shell.tsx";

export default function DesignSystem(): Markup {
  return (
    <Page title="Design system" subtitle="Shared components and their states. App code uses these exactly.">
      <Section title="Severity mark" description="The ✖ / ▲ / ● on a View row or Problems list entry.">
        <Row columns={SEVERITIES.length}>
          {SEVERITIES.map((level) => (
            <Figure title={level}>
              <div class="rounded-panel bg-panel p-3 shadow-panel">
                <SeverityMark level={level} />
              </div>
            </Figure>
          ))}
        </Row>
      </Section>

      <Section title="Tree row" description="One Document tree row: indent, optional severity mark, label.">
        <Row columns={4}>
          <Figure title="default">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<title>" state="default" />
            </div>
          </Figure>
          <Figure title="selected">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<title>" state="selected" />
            </div>
          </Figure>
          <Figure title="dimmed" caption="A Comment node.">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<!-- note -->" state="dimmed" />
            </div>
          </Figure>
          <Figure title="with severity" caption="Bubbles from a descendant Problem.">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<body>" state="default" severity="error" />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section
        title="Tree row — node kinds"
        description="Element disclosure, a CDATA marker, and a Declaration's subtler tone. A whitespace-only Text node has no display text, so it draws no row at all."
      >
        <Row columns={5}>
          <Figure title="Element, expanded">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<ul>" state="default" disclosure="expanded" />
            </div>
          </Figure>
          <Figure title="Element, collapsed">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={1} label="<ul>" state="default" disclosure="collapsed" />
            </div>
          </Figure>
          <Figure title="Text node">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={2} label="Hello world" state="default" />
            </div>
          </Figure>
          <Figure title="CDATA" caption="A Text node with the CDATA flag.">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={2} label="raw <markup> inside" state="default" cdata />
            </div>
          </Figure>
          <Figure title="Declaration" caption="Format and Lint never touch it.">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TreeRow depth={0} label='<?xml version="1.0"?>' state="subtle" />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section
        title="Search bar"
        description="Above the Document tree. Query, match position, next/previous, filter and hide-comments toggles. View state only."
      >
        <Row columns={2}>
          <Figure title="idle">
            <div class="w-64 rounded-panel bg-panel shadow-panel">
              <SearchBar query="" matchIndex={0} matchCount={0} />
            </div>
          </Figure>
          <Figure title="matched, filter + hide-comments on">
            <div class="w-64 rounded-panel bg-panel shadow-panel">
              <SearchBar query="intro" matchIndex={2} matchCount={5} filterOn commentsHidden />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section title="Detail field" description="One row of the Detail panel's Attribute key-value table.">
        <Row columns={2}>
          <Figure title="default">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <DetailField name="id" value="main" />
            </div>
          </Figure>
          <Figure title="editing" caption="Add, edit, rename, remove in place.">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <DetailField name="id" value="main" editing />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section title="Ghost row" description="Adds a new item in place: '+ Attribute' in the Detail panel.">
        <Row columns={1}>
          <Figure title="default">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <GhostRow label="Attribute" />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section
        title="Text panel"
        description="The Detail panel's content for a Text node: its whole text, not a table."
      >
        <Row columns={1}>
          <Figure title="default">
            <div class="w-48 rounded-panel bg-panel shadow-panel">
              <TextPanel text="Hello world, this is the opening paragraph." />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section
        title="Trailing comment"
        description="An Element's Detail panel content, after its Attributes: a comment on the same line, not a row of its own."
      >
        <Row columns={1}>
          <Figure title="default">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <TrailingComment text="<!-- keep -->" />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section
        title="Raw line"
        description="One line of the Raw pane's Document buffer: plain, highlighted (the selected Node's span), or with a Trailing whitespace marker."
      >
        <Row columns={3}>
          <Figure title="default">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <RawLine text='<p class="intro">' />
            </div>
          </Figure>
          <Figure title="highlighted" caption="Tree → text: the selected Node's source span.">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <RawLine text='<p class="intro">' highlight />
            </div>
          </Figure>
          <Figure title="with tail" caption="Show-whitespace toggle: · for a space, → for a tab.">
            <div class="w-48 rounded-panel bg-panel p-2 shadow-panel">
              <RawLine text="Hello world" tail="··" />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section
        title="Refusal"
        description="An Intent refused with a reason (Remark, Wrap, Insert/paste). The document stays unchanged."
      >
        <Row columns={1}>
          <Figure title="default">
            <div class="w-64 rounded-panel bg-panel p-2 shadow-panel">
              <Refusal reason="Nested comment — un-Remark refused" />
            </div>
          </Figure>
        </Row>
      </Section>

      <Section title="Problem row" description="One Problems list entry: severity mark, message, selectable.">
        <Row columns={2}>
          <Figure title="default">
            <div class="w-64 rounded-panel bg-panel p-2 shadow-panel">
              <ProblemRow severity="warning" message="Heading skips a level" />
            </div>
          </Figure>
          <Figure title="selected">
            <div class="w-64 rounded-panel bg-panel p-2 shadow-panel">
              <ProblemRow severity="warning" message="Heading skips a level" state="selected" />
            </div>
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
