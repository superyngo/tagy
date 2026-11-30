import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Breadcrumb, DetailField, ProblemRow, Region, TreeRow } from "../components/shell.tsx";

const WIDTH = 520;
const HEIGHT = 340;

function Tree(): Markup {
  return (
    <>
      <TreeRow depth={0} label="<html>" state="default" />
      <TreeRow depth={1} label="<head>" state="default" />
      <TreeRow depth={2} label="<title>" state="default" />
      <TreeRow depth={1} label="<body>" state="default" severity="error" />
      <TreeRow depth={2} label="<h1>" state="default" />
      <TreeRow depth={2} label="<p class=…>" state="selected" />
      <TreeRow depth={2} label="<!-- draft -->" state="dimmed" />
    </>
  );
}

function Detail(): Markup {
  return (
    <>
      <DetailField name="tag" value="p" />
      <DetailField name="class" value="intro" />
      <DetailField name="id" value="—" />
    </>
  );
}

function Problems(): Markup {
  return (
    <>
      <ProblemRow severity="error" message="Attribute value is not well-formed" state="selected" />
      <ProblemRow severity="warning" message="Heading skips a level" />
      <ProblemRow severity="info" message="Element not in schema" />
    </>
  );
}

/// Problems list is a bottom drawer spanning tree + detail; Detail panel is a thin right sidebar.
function OptionA(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Breadcrumb path={["html", "body", "p"]} />
      <div class="flex flex-1 min-h-0 overflow-hidden">
        <Region title="Document tree" grow>
          <Tree />
        </Region>
        <div class="w-36 shrink-0 border-l border-border">
          <Region title="Detail panel">
            <Detail />
          </Region>
        </div>
      </div>
      <div class="h-20 shrink-0 border-t border-border">
        <Region title="Problems (3)">
          <Problems />
        </Region>
      </div>
    </AppWindow>
  );
}

export default function ShellLayout(): Markup {
  return (
    <Page
      title="Shell layout — O5"
      subtitle="Where the Document tree, Detail panel, Problems list and Breadcrumb sit on the main screen. Desktop web width; same split renders in the Tauri shell."
    >
      <Section
        title="Main screen"
        description="Document tree ↔ Raw pane toggle in the same region (not shown here); Breadcrumb stays above it."
      >
        <Row columns={1}>
          <Figure
            title="Problems list as a bottom drawer"
            caption="Problems list spans the full width below tree + detail, like an editor's bottom panel. Detail panel is a thin sidebar only."
          >
            <OptionA />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
