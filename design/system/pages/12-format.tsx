import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Breadcrumb, Region, SearchBar, TreeButtons, TreeRow } from "../components/shell.tsx";
import { Header, StatusRow } from "../components/web.tsx";

/// A phone, 360 px wide.
function Phone(props: { changed?: boolean; status?: string }): Markup {
  return (
    <AppWindow width={360} height={420}>
      <Header file="books.xml" view="tree" unsaved={props.changed} canUndo={props.changed} />
      <Breadcrumb path={["catalog", "book"]} />
      <Region title="Document tree" end={<TreeButtons />} grow>
        <SearchBar query="" matchIndex={0} matchCount={0} />
        <TreeRow depth={0} label="<catalog>" state="default" disclosure="expanded" />
        <TreeRow depth={1} label='<book id="b1">' state="selected" disclosure="expanded" menu />
        <TreeRow depth={2} label="<title>" state="default" disclosure="collapsed" />
        <TreeRow depth={2} label="<price>" state="default" disclosure="collapsed" />
        <TreeRow depth={1} label='<book id="b2">' state="default" disclosure="collapsed" />
      </Region>
      <StatusRow>{props.status}</StatusRow>
    </AppWindow>
  );
}

export default function Format(): Markup {
  return (
    <Page
      title="Web page — Format"
      subtitle="The selected Nodes: Format in their menu, or the key =, as on page 10. This page is about the whole document, the key F."
    >
      <Section
        title="The button, and what is told"
        description="The tree looks the same after Format, so the bottom row says what happened. The same for the menu and the keys."
      >
        <Row columns={3}>
          <Figure
            title="The button"
            caption="A word in the title row, as the top row is full on a phone. It changes the file; the arrows only change the view."
          >
            <Phone />
          </Figure>
          <Figure title="Done" caption="One Undo takes it back. The selection and the open rows stay.">
            <Phone changed status="formatted" />
          </Figure>
          <Figure title="Nothing to change" caption="No undo step, and the file does not count as changed.">
            <Phone status="nothing to format" />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
