import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Button, DiffLine, Region, RepairErrorRow } from "../components/shell.tsx";

const WIDTH = 520;
const HEIGHT = 290;

/// Shown instead of the Document tree: the file has no tree yet, only this proposal.
function RepairScreen(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <div class="border-b border-border bg-surface px-2 py-1 text-label text-text">
        <span class="font-mono">notes.xml</span> <span class="text-muted">is not well-formed</span>
      </div>
      <div class="h-20 shrink-0 border-b border-border">
        <Region title="Errors (2)" grow>
          <RepairErrorRow location="4:3" reason="Element 'b' is missing its end tag" />
          <RepairErrorRow location="9:12" reason="Attribute value is not quoted" />
        </Region>
      </div>
      <div class="flex-1 overflow-hidden">
        <Region title="Proposed change" grow>
          <DiffLine kind="context" text="  <p>Hello <b>world</p>" />
          <DiffLine kind="remove" text="  <p>Hello <b>world</p>" />
          <DiffLine kind="add" text="  <p>Hello <b>world</b></p>" />
          <DiffLine kind="context" text="  <p class=intro>Draft</p>" />
          <DiffLine kind="remove" text="  <p class=intro>Draft</p>" />
          <DiffLine kind="add" text='  <p class="intro">Draft</p>' />
        </Region>
      </div>
      <div class="flex shrink-0 items-center justify-end gap-2 border-t border-border bg-surface px-2 py-1.5">
        <Button variant="secondary">Decline</Button>
        <Button variant="primary">Accept</Button>
      </div>
    </AppWindow>
  );
}

export default function RepairScreenPage(): Markup {
  return (
    <Page
      title="Repair proposal"
      subtitle="Shown before anything loads, when an XML-family file does not parse. Declining opens the Raw pane with the errors marked instead."
    >
      <Section
        title="Not well-formed"
        description="Every error (line, column, reason) and the proposed change as a highlighted diff."
      >
        <Row columns={1}>
          <Figure
            title="Repair proposal"
            caption="Accept loads the tree, unsaved. Decline opens the Raw pane with the errors marked."
          >
            <RepairScreen />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
