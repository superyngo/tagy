import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Region, SearchBar, TreeRow } from "../components/shell.tsx";

const WIDTH = 260;
const HEIGHT = 300;

/// Default: every Node, search idle.
function Default(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Region title="Document tree" grow>
        <SearchBar query="" matchIndex={0} matchCount={0} />
        <TreeRow depth={0} label="<html>" state="default" disclosure="expanded" />
        <TreeRow depth={1} label="<head>" state="default" disclosure="expanded" />
        <TreeRow depth={2} label="<title>" state="default" />
        <TreeRow depth={1} label="<body>" state="default" disclosure="expanded" />
        <TreeRow depth={2} label="<!-- intro -->" state="dimmed" />
        <TreeRow depth={2} label="<h1>" state="default" />
        <TreeRow depth={2} label="<p class=…>" state="default" />
      </Region>
    </AppWindow>
  );
}

/// Filtered to "intro": only matching Nodes and their ancestors stay; clearing restores the tree.
function Filtered(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Region title="Document tree" grow>
        <SearchBar query="intro" matchIndex={1} matchCount={2} filterOn />
        <TreeRow depth={0} label="<html>" state="default" disclosure="expanded" />
        <TreeRow depth={1} label="<body>" state="default" disclosure="expanded" />
        <TreeRow depth={2} label="<!-- intro -->" state="selected" />
        <TreeRow depth={2} label="<p class=…>" state="default" />
      </Region>
    </AppWindow>
  );
}

/// Comments hidden: the view toggle removes every Comment row; nothing else changes.
function CommentsHidden(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Region title="Document tree" grow>
        <SearchBar query="" matchIndex={0} matchCount={0} commentsHidden />
        <TreeRow depth={0} label="<html>" state="default" disclosure="expanded" />
        <TreeRow depth={1} label="<head>" state="default" disclosure="expanded" />
        <TreeRow depth={2} label="<title>" state="default" />
        <TreeRow depth={1} label="<body>" state="default" disclosure="expanded" />
        <TreeRow depth={2} label="<h1>" state="default" />
        <TreeRow depth={2} label="<p class=…>" state="default" />
      </Region>
    </AppWindow>
  );
}

export default function TreeSearch(): Markup {
  return (
    <Page
      title="Document tree — search, filter, comments"
      subtitle="The search bar sits above the Document tree. Search and filter are view state; they never change the document."
    >
      <Section title="Three states" description="Same document, same search bar, different view state.">
        <Row columns={3}>
          <Figure title="Default" caption="Every Node shown, search idle.">
            <Default />
          </Figure>
          <Figure title="Filtered" caption="Only Nodes matching “intro” and their ancestors; the match is selected.">
            <Filtered />
          </Figure>
          <Figure title="Comments hidden" caption="The hide-comments toggle removes every Comment row.">
            <CommentsHidden />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
