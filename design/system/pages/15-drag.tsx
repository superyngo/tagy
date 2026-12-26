import type { Child, Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import { AppWindow, RawLine, Refusal, Region, TreeRow } from "../components/shell.tsx";
import { DragChip, DropRow, StatusRow } from "../components/web.tsx";
import { COLOR } from "../theme.ts";

type Line = {
  depth: number;
  label: string;
  open?: boolean;
  /// Neither open nor closed: nothing is inside.
  leaf?: boolean;
  dimmed?: boolean;
};

const LIBRARY: Line[] = [
  { depth: 0, label: "<library>", open: true },
  { depth: 1, label: '<shelf n="1">', open: true },
  { depth: 2, label: '<book id="b1">' },
  { depth: 2, label: '<book id="b2">' },
  { depth: 1, label: '<shelf n="2">' },
  { depth: 1, label: "<!-- to sort -->", leaf: true, dimmed: true },
  { depth: 1, label: "<note>", leaf: true },
];
const NOTE = 6;

const DEEP: Line[] = [
  { depth: 0, label: "<library>", open: true },
  { depth: 1, label: '<shelf n="1">', open: true },
  { depth: 2, label: '<book id="b1">', open: true },
  { depth: 3, label: "<title>" },
  { depth: 3, label: "<year>" },
  { depth: 1, label: '<shelf n="2">' },
  { depth: 1, label: "<note>", leaf: true },
];

const SEVERAL: Line[] = [
  { depth: 0, label: "<library>", open: true },
  { depth: 1, label: '<shelf n="1">', open: true },
  { depth: 2, label: '<book id="b1">' },
  { depth: 2, label: '<book id="b2">' },
  { depth: 2, label: '<book id="b3">' },
  { depth: 2, label: '<book id="b4">' },
  { depth: 1, label: '<shelf n="2">' },
];

const PAGE: Line[] = [
  { depth: 0, label: "<body>", open: true },
  { depth: 1, label: "<p>", open: true },
  { depth: 2, label: "Roses are red,", leaf: true },
  { depth: 2, label: "<br>", leaf: true },
  { depth: 2, label: "violets are blue.", leaf: true },
  { depth: 1, label: "<hr>", leaf: true },
];

const MIXED: Line[] = [
  { depth: 0, label: "<body>", open: true },
  { depth: 1, label: "<p>", open: true },
  { depth: 2, label: "Hello ", leaf: true },
  { depth: 2, label: "<b>" },
  { depth: 2, label: " world", leaf: true },
  { depth: 1, label: "<footer>" },
];

const SHELF: Line[] = Array.from(
  { length: 11 },
  (_, index): Line => ({ depth: 2, label: `<book id="b${index + 1}">` }),
);

const HOVER_CLOSED: Line[] = LIBRARY;
const HOVER_OPENED: Line[] = [
  ...LIBRARY.slice(0, 4),
  { depth: 1, label: '<shelf n="2">', open: true },
  { depth: 2, label: '<book id="b3">' },
  { depth: 2, label: '<book id="b4">' },
  ...LIBRARY.slice(5),
];

/// Where the pointer is, in pixels of the window: on `row`, `down` pixels below its top edge.
type Point = { x: number; row: number; down: number };

/// Window border, title of the tree and its padding.
const FIRST_ROW = 24;
const ROW = 20;

/// The left edge of the text of a row of this depth.
const indent = (depth: number) => 9 + depth * 12;

/// The pointer of the system, drawn to show where it is. Not a part of the page.
function Cursor(props: { x: number; y: number; refused?: boolean }): Markup {
  if (props.refused) {
    return (
      <svg
        class="absolute"
        style={`left:${props.x - 8}px;top:${props.y - 8}px`}
        width="16"
        height="16"
        viewBox="0 0 16 16"
        aria-hidden="true"
      >
        <circle cx="8" cy="8" r="6" fill="none" stroke={COLOR.text} stroke-width="3" />
        <path d="M4 4 L12 12" stroke={COLOR.text} stroke-width="3" />
      </svg>
    );
  }
  return (
    <svg
      class="absolute"
      style={`left:${props.x}px;top:${props.y}px`}
      width="12"
      height="18"
      viewBox="0 0 12 18"
      aria-hidden="true"
    >
      <path d="M1 1 V15 L4.5 11.5 L7 17 L9.5 16 L7 10.5 H11.5 Z" fill={COLOR.text} stroke={COLOR.panel} />
    </svg>
  );
}

type Drop = { row: number; kind: "before" | "after" | "inside"; depth?: number };

function treeRow(line: Line, index: number, selected: number[], drop?: Drop): Markup {
  // Only comments are dimmed here, and each stands above the Node it belongs to.
  const goesAlong = line.dimmed && selected.includes(index + 1);
  const row = (
    <TreeRow
      depth={line.depth}
      label={line.label}
      state={selected.includes(index) ? "selected" : goesAlong ? "along" : line.dimmed ? "dimmed" : "default"}
      disclosure={line.leaf ? undefined : line.open ? "expanded" : "collapsed"}
    />
  );
  return drop?.row === index ? <DropRow drop={drop.kind} depth={drop.depth}>{row}</DropRow> : row;
}

/// A Document tree in its window, during a drag or just after one.
function Tree(props: {
  lines: Line[];
  /// Rows of what is dragged: they keep the colour of the selection.
  selected: number[];
  drop?: Drop;
  pointer?: Point;
  chip?: string;
  refused?: boolean;
  /// With the bottom row: `null` is an empty one.
  status?: string | null;
  rows?: number;
}): Markup {
  const rows = props.rows ?? props.lines.length;
  const height = FIRST_ROW + rows * ROW + 6 + (props.status === undefined ? 0 : 28);
  const y = props.pointer ? FIRST_ROW + props.pointer.row * ROW + props.pointer.down : 0;
  return (
    <div class="relative">
      <AppWindow width={260} height={height}>
        <Region title="Document tree" grow>
          {props.lines.map((line, index) => treeRow(line, index, props.selected, props.drop))}
        </Region>
        {props.status === undefined
          ? null
          : <StatusRow>{props.status === null ? null : <Refusal reason={props.status} />}</StatusRow>}
      </AppWindow>
      {props.pointer && props.chip
        ? (
          <span class="absolute flex" style={`left:${props.pointer.x + 10}px;top:${y + 12}px`}>
            <DragChip label={props.chip} />
          </span>
        )
        : null}
      {props.pointer ? <Cursor x={props.pointer.x} y={y} refused={props.refused} /> : null}
    </div>
  );
}

function textLine(text: string, marked: boolean): Markup {
  return <RawLine text={text} highlight={marked} />;
}

/// The text of the file; the lines of `marked` are what moves.
function File(props: { lines: string[]; marked: number[] }): Markup {
  return (
    <AppWindow width={260} height={FIRST_ROW + props.lines.length * 18 + 8}>
      <Region title="Text" grow>
        {props.lines.map((line, index) => textLine(line, props.marked.includes(index)))}
      </Region>
    </AppWindow>
  );
}

const BEFORE = [
  "<library>",
  '  <shelf n="1">…</shelf>',
  '  <shelf n="2">',
  '    <book id="b3"/>',
  "  </shelf>",
  "  <!-- to sort -->",
  "  <note/>",
  "</library>",
];
const AFTER = [
  "<library>",
  '  <shelf n="1">…</shelf>',
  '  <shelf n="2">',
  '    <book id="b3"/>',
  "    <!-- to sort -->",
  "    <note/>",
  "  </shelf>",
  "</library>",
];

/// The file after `<note/>` was dropped below `<year>`, at the given depth.
function levelText(depth: 1 | 2 | 3): { lines: string[]; marked: number[] } {
  const lines = [
    "<library>",
    '  <shelf n="1">',
    '    <book id="b1">',
    "      <title>Dune</title>",
    "      <year>1965</year>",
    "    </book>",
    "  </shelf>",
    '  <shelf n="2">…</shelf>',
    "</library>",
  ];
  const at = { 3: 5, 2: 6, 1: 7 }[depth];
  lines.splice(at, 0, `${"  ".repeat(depth)}<note/>`);
  return { lines, marked: [at] };
}

function Level(props: { depth: 1 | 2 | 3 }): Markup {
  return (
    <Tree
      lines={DEEP}
      selected={[6]}
      drop={{ row: 4, kind: "after", depth: props.depth }}
      pointer={{ x: indent(props.depth) + 8, row: 4, down: 17 }}
      chip="<note>"
    />
  );
}

/// One of the four places in `LIBRARY`.
function Place(props: { kind: "before" | "after" | "inside"; row: number; depth: number; down: number }): Markup {
  return (
    <Tree
      lines={LIBRARY}
      selected={[NOTE]}
      drop={{ row: props.row, kind: props.kind, depth: props.depth }}
      pointer={{ x: 170, row: props.row, down: props.down }}
      chip="<note>"
    />
  );
}

function Pictures(props: { children: Child }): Markup {
  return <Row columns={4}>{props.children}</Row>;
}

export default function Drag(): Markup {
  return (
    <Page
      title="Web page — drag a Node"
      subtitle="With a mouse or pen: press a row and move 5 px. A finger scrolls and opens the menu, as now; the keyboard moves a Node with X and v."
    >
      <Section
        title="Start"
        description="The dragged rows keep the colour of the selection, and a comment that goes along has a lighter one. A chip at the pointer says what is held."
      >
        <Pictures>
          <Figure title="One Node" caption="The comment above it goes along: its row has the same colour, but lighter.">
            <Tree lines={LIBRARY} selected={[NOTE]} pointer={{ x: 170, row: NOTE, down: 6 }} chip="<note>" />
          </Figure>
          <Figure title="Several Nodes" caption="Dragging one of the selected rows takes them all.">
            <Tree
              lines={SEVERAL}
              selected={[2, 3, 4]}
              drop={{ row: 6, kind: "inside" }}
              pointer={{ x: 170, row: 6, down: 10 }}
              chip="3 Nodes"
            />
          </Figure>
          <Figure title="The file before" caption="<note/> and its comment.">
            <File lines={BEFORE} marked={[5, 6]} />
          </Figure>
          <Figure
            title='After a drop inside <shelf n="2">'
            caption="They take the indentation of the new place."
          >
            <File lines={AFTER} marked={[4, 5]} />
          </Figure>
        </Pictures>
      </Section>
      <Section
        title="Where it lands"
        description="Top quarter of a row: before. Middle half: inside, as last child. Bottom quarter: after. A row that is not an Element has two halves: before and after."
      >
        <Pictures>
          <Figure title="Before" caption='A line above <shelf n="2">, from its depth.'>
            <Place kind="before" row={4} depth={1} down={3} />
          </Figure>
          <Figure title="Inside" caption="A frame around the Element.">
            <Place kind="inside" row={4} depth={1} down={10} />
          </Figure>
          <Figure title="After" caption='A line below <book id="b1">, from its depth.'>
            <Place kind="after" row={2} depth={2} down={17} />
          </Figure>
          <Figure
            title="First child of an open Element"
            caption="At the bottom of an open row the line starts one level deeper."
          >
            <Place kind="after" row={1} depth={2} down={17} />
          </Figure>
        </Pictures>
      </Section>
      <Section
        title="The level at the end of a subtree"
        description="Below <year> three places meet. The pointer left or right chooses; the start of the line shows which."
      >
        <Row columns={3}>
          <Figure title='In <book id="b1">' caption="After <year>.">
            <Level depth={3} />
          </Figure>
          <Figure title='In <shelf n="1">' caption='After <book id="b1">.'>
            <Level depth={2} />
          </Figure>
          <Figure title="In <library>" caption='After <shelf n="1">.'>
            <Level depth={1} />
          </Figure>
        </Row>
        <Row columns={3}>
          {([3, 2, 1] as const).map((depth) => (
            <Figure title="The file then">
              <File {...levelText(depth)} />
            </Figure>
          ))}
        </Row>
      </Section>
      <Section
        title="Where it cannot land"
        description="No line and no frame, and the pointer says no. The bottom row gives a reason where there is one to give."
      >
        <Pictures>
          <Figure
            title="On itself"
            caption="Also inside itself, or where nothing would change. No message; letting go does nothing."
          >
            <Tree
              lines={LIBRARY}
              selected={[1]}
              pointer={{ x: 140, row: 3, down: 10 }}
              chip='<shelf n="1">'
              refused
              status={null}
            />
          </Figure>
          <Figure title="A place that takes nothing" caption="The reason stands while the pointer is there.">
            <Tree
              lines={PAGE}
              selected={[5]}
              pointer={{ x: 170, row: 3, down: 10 }}
              chip="<hr>"
              refused
              status="nothing can go inside <br>"
              rows={7}
            />
          </Figure>
          <Figure title="Refused only on letting go: held" caption="Some reasons are known only when it is tried.">
            <Tree
              lines={MIXED}
              selected={[3]}
              drop={{ row: 5, kind: "inside" }}
              pointer={{ x: 170, row: 5, down: 10 }}
              chip="<b>"
              status={null}
              rows={7}
            />
          </Figure>
          <Figure title="Let go" caption="Nothing changed; the reason stays until the next key or press.">
            <Tree lines={MIXED} selected={[3]} status="this would join two texts into one" rows={7} />
          </Figure>
        </Pictures>
      </Section>
      <Section
        title="While holding"
        description="The tree scrolls within 32 px of its top or bottom edge, and a closed row opens after 600 ms."
      >
        <Pictures>
          <Figure title="At the bottom edge" caption="Faster the nearer the edge, also with the pointer at rest.">
            <Tree
              lines={SHELF.slice(0, 7)}
              selected={[1]}
              drop={{ row: 6, kind: "after", depth: 2 }}
              pointer={{ x: 130, row: 6, down: 16 }}
              chip='<book id="b2">'
              status={null}
            />
          </Figure>
          <Figure title="A moment later" caption="The rows have gone up by four; the place is found anew.">
            <Tree
              lines={SHELF.slice(4)}
              selected={[]}
              drop={{ row: 6, kind: "after", depth: 2 }}
              pointer={{ x: 130, row: 6, down: 16 }}
              chip='<book id="b2">'
              status={null}
            />
          </Figure>
          <Figure title="Resting on a closed row" caption="The frame says: inside, as last child.">
            <Tree
              lines={HOVER_CLOSED}
              selected={[NOTE]}
              drop={{ row: 4, kind: "inside" }}
              pointer={{ x: 170, row: 4, down: 10 }}
              chip="<note>"
              status={null}
              rows={9}
            />
          </Figure>
          <Figure
            title="It opens"
            caption="Now a place among its children can be chosen. If the drop is elsewhere, it closes again."
          >
            <Tree
              lines={HOVER_OPENED}
              selected={[8]}
              drop={{ row: 4, kind: "inside" }}
              pointer={{ x: 170, row: 4, down: 10 }}
              chip="<note>"
              status={null}
              rows={9}
            />
          </Figure>
        </Pictures>
      </Section>
    </Page>
  );
}
