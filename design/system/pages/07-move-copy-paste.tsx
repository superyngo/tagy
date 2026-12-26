import type { Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, Region, TreeRow } from "../components/shell.tsx";

const WIDTH = 220;
const HEIGHT = 190;

/// Move up or down swaps a Node with its neighbouring sibling, skipping hidden whitespace.
function ReorderSiblings(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Region title="Document tree" grow>
        <TreeRow depth={1} label="<h1>Title</h1>" state="default" />
        <TreeRow depth={1} label="<p class=intro>" state="selected" />
        <TreeRow depth={1} label="<p class=body>" state="default" />
        <div class="pl-4 text-micro text-dim">↓ Move down</div>
        <TreeRow depth={1} label="<h1>Title</h1>" state="default" />
        <TreeRow depth={1} label="<p class=body>" state="default" />
        <TreeRow depth={1} label="<p class=intro>" state="selected" />
      </Region>
    </AppWindow>
  );
}

/// Move into another parent places the Node before, after, or inside a target; it keeps the
/// Node's ID and its subtree's, and is refused like any edit invalid for the Source format.
function IntoAnotherParent(): Markup {
  return (
    <AppWindow width={WIDTH} height={HEIGHT}>
      <Region title="Document tree" grow>
        <TreeRow depth={0} label="<section>" state="default" disclosure="expanded" />
        <TreeRow depth={1} label="<p class=note>" state="selected" />
        <TreeRow depth={0} label="<aside>" state="default" disclosure="collapsed" />
        <div class="pl-4 text-micro text-dim">↓ Move into &lt;aside&gt;</div>
        <TreeRow depth={0} label="<section>" state="default" disclosure="collapsed" />
        <TreeRow depth={0} label="<aside>" state="default" disclosure="expanded" />
        <TreeRow depth={1} label="<p class=note>" state="selected" />
      </Region>
    </AppWindow>
  );
}

export default function MoveCopyPaste(): Markup {
  return (
    <Page
      title="Move, copy, and paste"
      subtitle="Move reorders a Node among siblings or puts it into another parent; its comments go with it. Copy, cut, and paste add no new figures here: a refused paste is the same Refusal already shown for Insert, and a pasted Node is a plain new row like any other."
    >
      <Section
        title="Move"
        description="Acts on the Node's Extent: its leading comments, Trailing comment and Trailing blank lines move with it. As a last child it takes no blank lines along."
      >
        <Row columns={2}>
          <Figure title="Reorder among siblings" caption="Swaps with the neighbouring sibling.">
            <ReorderSiblings />
          </Figure>
          <Figure title="Into another parent" caption="Takes the new siblings' indentation, like an insert.">
            <IntoAnotherParent />
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
