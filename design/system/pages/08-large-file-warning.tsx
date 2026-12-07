import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Button, Region, TreeRow } from "../components/shell.tsx";

const WIDTH = 260;
const HEIGHT = 170;

/// Above a size threshold (50 MB to start) the host warns before loading; the user can
/// continue or back out. Shown instead of the tree while the file is still closed.
function SizeWarning(): Markup {
  return (
    <div class="relative inline-block">
      <AppWindow width={WIDTH} height={HEIGHT}>
        <Region title="Document tree" grow>
          <TreeRow depth={0} label="<html>" state="subtle" />
          <TreeRow depth={1} label="<body>" state="subtle" />
        </Region>
      </AppWindow>
      <div class="absolute inset-0 flex items-center justify-center bg-panel/70">
        <div class="w-56 rounded-panel border border-border bg-surface p-3 shadow-menu">
          <div class="text-label font-semibold text-text">Large file</div>
          <p class="mt-1 text-label text-muted">notes.xml is 62 MB. Opening it may be slow.</p>
          <div class="mt-3 flex justify-end gap-2">
            <Button variant="secondary">Cancel</Button>
            <Button variant="primary">Open anyway</Button>
          </div>
        </div>
      </div>
    </div>
  );
}

export default function LargeFileWarning(): Markup {
  return (
    <Page
      title="Large file warning"
      subtitle="A 10 MB file opens in about a second; above a size threshold the host warns before loading at all."
    >
      <Section title="Before loading" description="Streaming or partial loading is not in the first wave.">
        <Row columns={1}>
          <Figure title="Size warning" caption="Continuing opens the file anyway; Cancel leaves it closed.">
            <SizeWarning />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
