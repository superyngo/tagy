import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, DetailField, GhostRow, Region, TextPanel } from "../components/shell.tsx";

const WIDTH = 180;
const HEIGHT = 140;

/// Selecting an Element: its Attributes as a key-value table, plus the affordance to add one.
function ElementSelected(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Region title="Detail panel" grow>
        <DetailField name="tag" value="p" />
        <DetailField name="class" value="intro" />
        <DetailField name="id" value="—" />
        <GhostRow label="Attribute" />
      </Region>
    </AppWindow>
  );
}

/// Editing one field in place: the value becomes an editable box, the rest stay plain text.
function EditingField(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Region title="Detail panel" grow>
        <DetailField name="tag" value="p" />
        <DetailField name="class" value="intro" editing />
        <DetailField name="id" value="—" />
        <GhostRow label="Attribute" />
      </Region>
    </AppWindow>
  );
}

/// Selecting a Text node: its whole text, not a key-value table.
function TextNodeSelected(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Region title="Detail panel" grow>
        <TextPanel text="Hello world, this is the opening paragraph of the draft." />
      </Region>
    </AppWindow>
  );
}

export default function DetailPanel(): Markup {
  return (
    <Page
      title="Detail panel — Attributes and text"
      subtitle="Selecting a row opens the Detail panel: an Element's Attributes as a key-value table, or a Text node's whole text."
    >
      <Section
        title="Three states"
        description="Add, edit, rename, remove an Attribute in place; a Text node has no table at all."
      >
        <Row columns={3}>
          <Figure
            title="Element selected"
            caption="The full Attribute table; truncated values in the row become readable here."
          >
            <ElementSelected />
          </Figure>
          <Figure title="Editing a value" caption="The edited field becomes an editable box; the rest stay plain text.">
            <EditingField />
          </Figure>
          <Figure title="Text node selected" caption="Its whole text, not a table — a Text node has no Attributes.">
            <TextNodeSelected />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
