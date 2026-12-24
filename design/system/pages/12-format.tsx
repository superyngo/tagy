import type { Child, Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Breadcrumb, OpenCloseAll, Region, SearchBar, TitleIcon, TreeRow } from "../components/shell.tsx";
import { Header, Menu, type MenuItem, StatusRow } from "../components/web.tsx";

/// The Node menu when it also has the whole document.
const MENU_WITH_DOCUMENT: MenuItem[][] = [
  [
    { label: "Insert…", key: "a" },
    { label: "Wrap in a tag…", key: "t" },
    { label: "Unwrap", key: "T" },
    { label: "Turn into a comment", key: "r" },
    { label: "Format", key: "=" },
    { label: "Format the document", key: "F", state: "hover" },
  ],
  [
    { label: "Move up", key: "K" },
    { label: "Move down", key: "J" },
  ],
  [
    { label: "Cut", key: "X" },
    { label: "Copy", key: "c" },
    { label: "Paste", key: "v", state: "disabled" },
  ],
  [{ label: "Delete", key: "d" }],
];

function FormatWord(): Markup {
  return (
    <span class="-my-1.5 inline-flex h-5 shrink-0 items-center rounded-control px-1.5" title="Format the document (F)">
      Format
    </span>
  );
}

function FormatIcon(): Markup {
  return <TitleIcon label="Format the document (F)" path="M4 5h16M10 12h10M10 19h10M4 10l2 2-2 2" />;
}

/// A phone, 360 px wide. `format` stands left of the two arrows.
function Phone(props: { format?: Child; menu?: boolean; changed?: boolean; status?: string }): Markup {
  return (
    <div class="relative">
      <AppWindow width={360} height={420}>
        <Header file="books.xml" view="tree" unsaved={props.changed} canUndo={props.changed} />
        <Breadcrumb path={["catalog", "book"]} />
        <Region
          title="Document tree"
          end={
            <>
              {props.format ?? ""}
              <OpenCloseAll />
            </>
          }
          grow
        >
          <SearchBar query="" matchIndex={0} matchCount={0} />
          <TreeRow depth={0} label="<catalog>" state="default" disclosure="expanded" />
          <TreeRow depth={1} label='<book id="b1">' state="selected" disclosure="expanded" menu />
          <TreeRow depth={2} label="<title>" state="default" disclosure="collapsed" />
          <TreeRow depth={2} label="<price>" state="default" disclosure="collapsed" />
          <TreeRow depth={1} label='<book id="b2">' state="default" disclosure="collapsed" />
        </Region>
        <StatusRow>{props.status}</StatusRow>
      </AppWindow>
      {props.menu
        ? (
          <div class="absolute top-20 right-2">
            <Menu groups={MENU_WITH_DOCUMENT} />
          </div>
        )
        : null}
    </div>
  );
}

export default function Format(): Markup {
  return (
    <Page
      title="Web page — Format"
      subtitle="The selected Nodes: Format in their menu, or the key =, as on page 10. This page is about the whole document, the key F."
    >
      <Section
        title="Where the whole document is formatted"
        description="One of the three. All fit a phone 360 px wide; the top row does not have room for one more button there."
      >
        <Row columns={3}>
          <Figure
            title="A · A word in the title row"
            caption="Recommended. It says what it does, and looks different from the arrows, which only change the view."
          >
            <Phone format={<FormatWord />} />
          </Figure>
          <Figure
            title="B · An icon in the title row"
            caption="The smallest. On a phone nothing tells what it means before it is tapped, and it changes the file."
          >
            <Phone format={<FormatIcon />} />
          </Figure>
          <Figure
            title="C · Only in the menu"
            caption="No new button. Harder to find, and one line away from Format for the selected Node."
          >
            <Phone menu />
          </Figure>
        </Row>
      </Section>
      <Section
        title="What is told"
        description="The tree looks the same after Format, so the bottom row says what happened. The same for the menu and the keys."
      >
        <Row columns={3}>
          <Figure title="Done" caption="One Undo takes it back. The selection and the open rows stay.">
            <Phone format={<FormatWord />} changed status="formatted" />
          </Figure>
          <Figure title="Nothing to change" caption="No undo step, and the file does not count as changed.">
            <Phone format={<FormatWord />} status="nothing to format" />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
