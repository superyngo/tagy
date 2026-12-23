import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Button, DiffLine, Region, RepairErrorRow } from "../components/shell.tsx";

const WIDTH = 520;
const HEIGHT = 260;

/// Shown instead of the Document tree: the file has no tree yet, only this proposal.
function RepairScreen(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <div class="border-b border-border bg-surface px-2 py-1 text-label text-text">
        <span class="font-mono">notes.xml</span> <span class="text-muted">is not well-formed</span>
      </div>
      <Region title="2 errors and the proposed changes" grow>
        <RepairErrorRow location="4:19" reason="<b> has no end tag" />
        <DiffLine kind="remove" line={4} before="  <p>Hello <b>world" changed="" after="</p>" />
        <DiffLine kind="add" line={4} before="  <p>Hello <b>world" changed="</b>" after="</p>" />
        <div class="h-2" />
        <RepairErrorRow location="9:12" reason="attribute value must be quoted" />
        <DiffLine kind="remove" line={9} before="  <p class=" changed="intro" after=">Draft</p>" />
        <DiffLine kind="add" line={9} before="  <p class=" changed='"intro"' after=">Draft</p>" />
      </Region>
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
        description="Each error (line, column, reason) with its own change right below it."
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
