import type { Child, Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import {
  AppWindow,
  Breadcrumb,
  DetailField,
  FixButton,
  GhostRow,
  ProblemRow,
  Region,
  SearchBar,
  TreeButtons,
  TreeRow,
} from "../components/shell.tsx";
import { Header, ProblemCount, StatusRow } from "../components/web.tsx";

function Tree(props: { closed?: boolean }): Markup {
  return (
    <>
      <SearchBar query="" matchIndex={0} matchCount={0} />
      <TreeRow depth={0} label="<svg>" state="default" disclosure="expanded" />
      {props.closed
        ? <TreeRow depth={1} label="<defs>" state="default" disclosure="collapsed" severity="warning" />
        : (
          <>
            <TreeRow depth={1} label="<defs>" state="default" disclosure="expanded" />
            <TreeRow depth={2} label='<linearGradient id="a">' state="default" severity="warning" />
          </>
        )}
      <TreeRow depth={1} label="<g>" state="default" disclosure="expanded" />
      <TreeRow depth={2} label='<path id="a">' state="selected" severity="warning" menu />
      <TreeRow depth={1} label='<circle id="c">' state="default" />
    </>
  );
}

function Detail(): Markup {
  return (
    <Region title="Detail panel">
      <DetailField name="tag" value="path" />
      <DetailField name="id" value="a" />
      <GhostRow label="Attribute" />
    </Region>
  );
}

function Problems(): Markup {
  return (
    <div class="shrink-0 border-t border-border">
      <Region
        title="Problems"
        end={
          <>
            <span>2/2</span>
            <span>✕</span>
          </>
        }
      >
        <ProblemRow severity="warning" message="the ID 'a' is not unique (1 of 2)" />
        <ProblemRow severity="warning" message="the ID 'a' is not unique (2 of 2)" state="selected" />
      </Region>
    </div>
  );
}

function Wide(props: { open?: boolean }): Markup {
  return (
    <AppWindow width={620} height={360}>
      <Header file="icon.svg" view="tree" />
      <Breadcrumb path={["svg", "g", "path"]} />
      <div class="flex min-h-0 flex-1">
        <Region title="Document tree" end={<TreeButtons />} grow>
          <Tree closed={!props.open} />
        </Region>
        <div class="w-48 shrink-0 border-l border-border">
          <Detail />
        </div>
      </div>
      {props.open ? <Problems /> : null}
      <StatusRow problems={2} open={props.open} />
    </AppWindow>
  );
}

/// A phone, 360 px wide.
function Phone(props: { above?: boolean; open?: boolean }): Markup {
  const buttons: Child = props.above
    ? (
      <>
        <ProblemCount count={2} />
        <TreeButtons />
      </>
    )
    : <TreeButtons />;
  return (
    <AppWindow width={360} height={420}>
      <Header file="icon.svg" view="tree" />
      <Breadcrumb path={["svg", "g", "path"]} />
      <Region title="Document tree" end={buttons} grow>
        <Tree />
      </Region>
      {props.open ? <Problems /> : (
        <div class="h-32 shrink-0 border-t border-border">
          <Detail />
        </div>
      )}
      <StatusRow problems={props.above ? undefined : 2} open={props.open} />
    </AppWindow>
  );
}

const NOT_VALIDATED = "not validated: a web page cannot read the DTD beside the file: catalog.dtd";

function Entries(props: { place: string; children: Child }): Markup {
  return (
    <div class="shrink-0 border-t border-border">
      <Region
        title="Problems"
        end={
          <>
            <span>{props.place}</span>
            <span>✕</span>
          </>
        }
      >
        {props.children}
      </Region>
    </div>
  );
}

/// A file that does not fit its DTD.
function Invalid(): Markup {
  return (
    <AppWindow width={620} height={360}>
      <Header file="app.plist" view="tree" />
      <Breadcrumb path={["plist", "array", "dict", "string"]} />
      <Region title="Document tree" end={<TreeButtons />} grow>
        <SearchBar query="" matchIndex={0} matchCount={0} />
        <TreeRow depth={0} label='<plist version="1.0">' state="default" disclosure="expanded" />
        <TreeRow depth={1} label="<array>" state="default" disclosure="expanded" />
        <TreeRow depth={2} label="<dict>" state="default" disclosure="collapsed" severity="error" />
        <TreeRow depth={2} label="<dict>" state="default" disclosure="expanded" />
        <TreeRow depth={3} label="<string>" state="selected" disclosure="collapsed" severity="error" menu />
      </Region>
      <Entries place="2/2">
        <ProblemRow severity="error" message="<strin> is not declared in the DTD" />
        <ProblemRow
          severity="error"
          message="<string> is not allowed here in <dict>; expected <key>"
          state="selected"
        />
      </Entries>
      <StatusRow problems={2} worst="error" open />
    </AppWindow>
  );
}

/// Its DTD cannot be read, so only Lint ran.
function NoDtd(props: { phone?: boolean; whole?: boolean }): Markup {
  return (
    <AppWindow width={props.phone ? 360 : 620} height={props.phone ? 300 : 360}>
      <Header file="catalog.xml" view="tree" />
      <Breadcrumb path={["catalog"]} />
      <Region title="Document tree" end={<TreeButtons />} grow>
        <SearchBar query="" matchIndex={0} matchCount={0} />
        <TreeRow depth={0} label="<catalog>" state="selected" disclosure="expanded" severity="warning" menu />
        <TreeRow depth={1} label='<book id="b1">' state="default" disclosure="collapsed" />
      </Region>
      <Entries place="1/1">
        <ProblemRow severity="warning" message={NOT_VALIDATED} state="selected" />
      </Entries>
      <StatusRow problems={1} open>{props.whole ? <span>{NOT_VALIDATED}</span> : null}</StatusRow>
    </AppWindow>
  );
}

/// A page with two Problems that tagy can fix. `inTitle`: one button, for the chosen entry.
function Fixable(props: { phone?: boolean; inTitle?: boolean; other?: boolean }): Markup {
  const own = !props.inTitle;
  const chosen = (at: boolean) => at ? "selected" : undefined;
  return (
    <AppWindow width={props.phone ? 360 : 620} height={360}>
      <Header file="index.html" view="tree" />
      <Breadcrumb path={props.other ? ["html", "body", "center"] : ["html", "body", "DIV"]} />
      <Region title="Document tree" end={<TreeButtons />} grow>
        <SearchBar query="" matchIndex={0} matchCount={0} />
        <TreeRow depth={0} label="<html>" state="default" disclosure="expanded" />
        <TreeRow depth={1} label="<body>" state="default" disclosure="expanded" />
        <TreeRow
          depth={2}
          label='<DIV class="card">'
          state={props.other ? "default" : "selected"}
          disclosure="collapsed"
          severity="info"
          menu={!props.other}
        />
        <TreeRow
          depth={2}
          label="<center>"
          state={props.other ? "selected" : "default"}
          disclosure="collapsed"
          severity="info"
          menu={props.other}
        />
        <TreeRow depth={2} label="<P>" state="default" disclosure="collapsed" severity="info" />
      </Region>
      <div class="shrink-0 border-t border-border">
        <Region
          title="Problems"
          end={
            <>
              {props.inTitle ? <FixButton off={props.other} /> : null}
              <span>{props.other ? "2/3" : "1/3"}</span>
              <span>✕</span>
            </>
          }
        >
          <ProblemRow
            severity="info"
            message="<DIV> and </div> differ in upper and lower case"
            state={chosen(!props.other)}
            fix={own}
          />
          <ProblemRow
            severity="info"
            message="<center> is no longer part of HTML"
            state={chosen(props.other ?? false)}
          />
          <ProblemRow severity="info" message="<P> and </p> differ in upper and lower case" fix={own} />
        </Region>
      </div>
      <StatusRow problems={3} worst="info" open />
    </AppWindow>
  );
}

export default function ProblemsPage(): Markup {
  return (
    <Page
      title="Web page — Problems"
      subtitle="Where the number and the list of Problems stand. The marks in the tree and the list at the bottom are those of page 01."
    >
      <Section
        title="Wide window"
        description="The list never opens by itself. The key p or a click on the number opens it; ✕, Esc or p closes it."
      >
        <Row columns={2}>
          <Figure
            title="Closed"
            caption="Marked rows, and the number at the end of the bottom row. A closed row has the mark of what is inside it."
          >
            <Wide />
          </Figure>
          <Figure
            title="Open"
            caption="As high as its entries, at most a third of the window. A click or ↑ ↓ on an entry selects its Node in the tree."
          >
            <Wide open />
          </Figure>
        </Row>
      </Section>
      <Section
        title="Phone"
        description="Two places for the number, to choose from. The list is the same for both."
      >
        <Row columns={3}>
          <Figure
            title="A. In the bottom row (recommended)"
            caption="Beside the place where the list opens, and near the thumb. A long message is cut before it."
          >
            <Phone />
          </Figure>
          <Figure
            title="B. In the title row of the tree"
            caption="Always beside the marks, but this row then has four things in it."
          >
            <Phone above />
          </Figure>
          <Figure
            title="The list, open"
            caption="It takes the place of the Detail panel, so that the tree keeps its rows. Closing it brings the panel back."
          >
            <Phone open />
          </Figure>
        </Row>
      </Section>
      <Section
        title="Errors"
        description="What does not fit the DTD of the file. The list and the marks stay as they are; only the sign and its color are others."
      >
        <Row columns={2}>
          <Figure
            title="Does not fit the DTD"
            caption="The number has the sign of the most severe Problem: ✖ as soon as there is one error."
          >
            <Invalid />
          </Figure>
          <Figure
            title="The DTD cannot be read"
            caption="One warning at the root Element. Saving and editing go on as before."
          >
            <NoDtd />
          </Figure>
        </Row>
      </Section>
      <Section
        title="A long message on a phone"
        description="These messages are longer than those of Lint. Two ways, to choose from."
      >
        <Row columns={3}>
          <Figure
            title="A. Cut"
            caption="As now. A phone never shows which file it is, or what was expected."
          >
            <NoDtd phone />
          </Figure>
          <Figure
            title="B. Whole in the bottom row (recommended)"
            caption="When the chosen entry is cut, the bottom row has it whole, on more lines if needed."
          >
            <NoDtd phone whole />
          </Figure>
        </Row>
      </Section>
      <Section
        title="A Problem that tagy can fix"
        description="So far one kind: a start and an end tag that differ in case. Both are then written in lower case. The key m does the same, and Undo takes it back. Two places for the button, to choose from."
      >
        <Row columns={2}>
          <Figure
            title="A. At the end of the entry (recommended)"
            caption="It shows at once which ones can be fixed, and fixes any with one click. Entries without a fix stay as they are."
          >
            <Fixable />
          </Figure>
          <Figure
            title="B. In the title of the list"
            caption="One button for the chosen entry: first choose, then fix. It is off when there is no fix, as here."
          >
            <Fixable inTitle other />
          </Figure>
        </Row>
        <Row columns={3}>
          <Figure title="A. On a phone" caption="A long message is cut before the button.">
            <Fixable phone />
          </Figure>
          <Figure
            title="B. On a phone"
            caption="The button stays in one place, but the title has one more thing in it."
          >
            <Fixable phone inTitle />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
