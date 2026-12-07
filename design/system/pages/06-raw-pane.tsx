import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Breadcrumb, Button, RawLine, Region } from "../components/shell.tsx";

const WIDTH = 300;
const HEIGHT = 200;

function Footer(): Markup {
  return (
    <div class="flex shrink-0 items-center justify-end gap-2 border-t border-border bg-surface px-2 py-1.5">
      <Button variant="secondary">Cancel</Button>
      <Button variant="primary">Apply</Button>
    </div>
  );
}

/// Selecting a Node in the tree selects its source span here; the mapping also runs the other
/// way, from the caret back to the Node.
function SelectionMapped(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Breadcrumb path={["html", "body", "p"]} />
      <Region title="Raw pane" grow>
        <RawLine text="<body>" />
        <RawLine text="  <h1>Title</h1>" />
        <RawLine text='  <p class="intro">Hello world</p>' highlight />
        <RawLine text="</body>" />
      </Region>
    </AppWindow>
  );
}

/// Typing shows Apply and Cancel; Apply parses the whole buffer and replaces the document as
/// one atomic Intent. While the buffer is dirty, caret mapping pauses.
function UnappliedChanges(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Breadcrumb path={["html", "body", "p"]} />
      <Region title="Raw pane" grow>
        <RawLine text="<body>" />
        <RawLine text="  <h1>Title</h1>" />
        <RawLine text='  <p class="lead">Hello world</p>' />
        <RawLine text="</body>" />
      </Region>
      <Footer />
    </AppWindow>
  );
}

/// A view-only toggle, off by default: marks Trailing whitespace so it stops being invisible.
function ShowWhitespace(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Breadcrumb path={["html", "body", "p"]} />
      <Region title="Raw pane" grow>
        <RawLine text="<body>" />
        <RawLine text="  Line one" tail="··" />
        <RawLine text="  Line two" />
        <RawLine text="</body>" />
      </Region>
    </AppWindow>
  );
}

export default function RawPane(): Markup {
  return (
    <Page
      title="Raw pane"
      subtitle="A second view of the same Session: the whole document as text, always editable, two-way mapped to the tree."
    >
      <Section
        title="Three states"
        description="The Breadcrumb stays live above the Raw pane, same as above the tree."
      >
        <Row columns={3}>
          <Figure
            title="Selection mapped"
            caption="Tree → text: selecting a Node highlights its source span."
          >
            <SelectionMapped />
          </Figure>
          <Figure
            title="Unapplied changes"
            caption="Apply and Cancel appear once the buffer differs from the document."
          >
            <UnappliedChanges />
          </Figure>
          <Figure
            title="Show whitespace"
            caption="Trailing spaces as ·, tabs as →. An Apply that doesn't parse opens the Repair proposal instead."
          >
            <ShowWhitespace />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
