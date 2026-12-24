import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import {
  AppWindow,
  Breadcrumb,
  Button,
  Chip,
  DetailField,
  GhostRow,
  OpenCloseAll,
  RawLine,
  Refusal,
  Region,
  SearchBar,
  TrailingComment,
  TreeRow,
} from "../components/shell.tsx";
import { Header, StartPanel, StatusRow } from "../components/web.tsx";

function BookTree(): Markup {
  return (
    <>
      <TreeRow depth={0} label='<?xml version="1.0"?>' state="subtle" />
      <TreeRow depth={0} label="<!-- a basic document -->" state="dimmed" />
      <TreeRow depth={0} label="<catalog>" state="default" disclosure="expanded" />
      <TreeRow depth={1} label='<book id="b1" lang="en">' state="selected" disclosure="expanded" menu />
      <TreeRow depth={2} label="<title>" state="default" disclosure="expanded" />
      <TreeRow depth={3} label="Example" state="default" />
      <TreeRow depth={2} label='<price currency="USD">' state="default" disclosure="collapsed" />
      <TreeRow depth={2} label="<empty>" state="default" />
      <TreeRow depth={2} label="<notes>" state="default" disclosure="expanded" />
      <TreeRow depth={3} label="raw <markup> inside" state="default" cdata />
      <TreeRow depth={1} label='<book id="b2" lang="zh">' state="default" disclosure="collapsed" />
    </>
  );
}

function BookDetail(): Markup {
  return (
    <>
      <DetailField name="tag" value="book" />
      <DetailField name="id" value="b1" />
      <DetailField name="lang" value="en" />
      <GhostRow label="Attribute" />
      <TrailingComment text="<!-- first print -->" />
    </>
  );
}

function MainWindow(): Markup {
  return (
    <AppWindow width={1080} height={460}>
      <Header file="books.xml" unsaved canUndo view="tree" />
      <Breadcrumb path={["catalog", "book"]} />
      <div class="flex min-h-0 flex-1">
        <Region title="Document tree" end={<OpenCloseAll />} grow>
          <SearchBar query="" matchIndex={0} matchCount={0} />
          <BookTree />
        </Region>
        <div class="w-72 shrink-0 border-l border-border">
          <Region title="Detail panel">
            <BookDetail />
          </Region>
        </div>
      </div>
      <StatusRow>
        <Refusal reason="'--' is not allowed in a comment" />
      </StatusRow>
    </AppWindow>
  );
}

function NarrowWindow(props: { width: number; inSearchRow?: boolean }): Markup {
  return (
    <AppWindow width={props.width} height={440}>
      <Header file="books.xml" view="tree" />
      <Breadcrumb path={["catalog", "book"]} />
      <Region title="Document tree" end={props.inSearchRow ? "" : <OpenCloseAll />} grow>
        <SearchBar query="" matchIndex={0} matchCount={0} end={props.inSearchRow ? <OpenCloseAll /> : ""} />
        <BookTree />
      </Region>
      <div class="h-32 shrink-0 border-t border-border">
        <Region title="Detail panel">
          <BookDetail />
        </Region>
      </div>
      <StatusRow>saved</StatusRow>
    </AppWindow>
  );
}

function TextWindow(): Markup {
  return (
    <AppWindow width={580} height={440}>
      <Header file="notes.xml" unsaved canUndo view="text" noTree />
      <Region
        title="Raw pane"
        end={
          <>
            <Chip label="Whitespace" />
            <span>changed</span>
            <span>4:19</span>
          </>
        }
        grow
      >
        <RawLine text='<?xml version="1.0"?>' mark="none" />
        <RawLine text="<notes>" mark="none" />
        <RawLine text="  <!-- not finished -->" mark="none" />
        <RawLine text="  <p>Hello <b>world</p>" mark="error" />
        <RawLine text="  <p>More</p>" mark="none" />
        <RawLine text="</notes>" mark="none" />
      </Region>
      <div class="flex shrink-0 items-center justify-end gap-2 border-t border-border bg-surface px-2 py-1.5">
        <Button variant="secondary">Cancel</Button>
        <Button variant="primary">Apply</Button>
      </div>
      <StatusRow>
        <Refusal reason="<b> has no end tag" />
      </StatusRow>
    </AppWindow>
  );
}

function StartWindow(props: { dropping?: boolean }): Markup {
  return (
    <AppWindow width={520} height={260}>
      <StartPanel dropping={props.dropping}>
        {props.dropping ? <span class="text-title font-semibold text-accent">Drop to open</span> : (
          <>
            <span class="text-title font-semibold text-text">Drop an XML file here</span>
            <div class="flex gap-2">
              <Button variant="secondary">Try an example</Button>
              <Button variant="primary">Open a file</Button>
            </div>
            <span class="text-label text-muted">The file stays on this device.</span>
          </>
        )}
      </StartPanel>
    </AppWindow>
  );
}

export default function WebWindow(): Markup {
  return (
    <Page
      title="Web page — the window"
      subtitle="The approved split of page 01 in the browser, without the Problems list: it comes with Lint and Validate."
    >
      <Section title="Main window" description="A file is open, something is changed, and the last action was refused.">
        <Row columns={1}>
          <Figure
            title="Document tree"
            caption="The border of the Detail panel can be dragged; at the edge the panel hides and its border stays. ● = not saved yet."
          >
            <MainWindow />
          </Figure>
        </Row>
      </Section>
      <Section title="Start" description="No file is open yet.">
        <Row columns={2}>
          <Figure title="Start page">
            <StartWindow />
          </Figure>
          <Figure
            title="A file held over the page"
            caption="Dropping works on an open file too; it asks first if that is not saved."
          >
            <StartWindow dropping />
          </Figure>
        </Row>
      </Section>
      <Section title="Other forms" description="The same window when there is less room, and with the text shown.">
        <Row columns={2}>
          <Figure title="Narrow window" caption="Below 640 px the Detail panel goes under the tree.">
            <NarrowWindow width={460} />
          </Figure>
          <Figure
            title="Text of a broken file, after some typing"
            caption="✖ marks a line with an error; the bottom row gives the reason for the caret's line. Tree is off until the text parses. Whitespace shows the spaces at line ends."
          >
            <TextWindow />
          </Figure>
        </Row>
      </Section>
      <Section title="Open and close all — where?" description="To decide. The rest of this page draws A.">
        <Row columns={2}>
          <Figure title="A. In the title row" caption="A phone. The search field keeps its room.">
            <NarrowWindow width={360} />
          </Figure>
          <Figure title="B. In the search row" caption="A phone. The search field has little room left.">
            <NarrowWindow width={360} inSearchRow />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
