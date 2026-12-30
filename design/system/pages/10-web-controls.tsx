import type { Child, Markup } from "@design/jsx/jsx-runtime";
import { Figure, Page, Row, Section } from "../components/page.tsx";
import {
  AppWindow,
  Button,
  DetailField,
  GhostRow,
  InlineField,
  NameField,
  Refusal,
  Region,
  TreeRow,
} from "../components/shell.tsx";
import { Dialog, FocusRing, LanguageSwitch, Menu, type MenuItem, ToolButton, ViewSwitch } from "../components/web.tsx";

const NODE_MENU: MenuItem[][] = [
  [
    { label: "Insert…", key: "a", state: "hover" },
    { label: "Wrap in a tag…", key: "t" },
    { label: "Unwrap", key: "T" },
    { label: "Turn into a comment", key: "r" },
    { label: "Format", key: "=" },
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

const SEVERAL_MENU: MenuItem[][] = [
  [
    { label: "Insert…", key: "a", state: "disabled" },
    { label: "Wrap in a tag…", key: "t", state: "hover" },
    { label: "Unwrap", key: "T", state: "disabled" },
    { label: "Turn into a comment", key: "r" },
    { label: "Format", key: "=" },
  ],
  [
    { label: "Move up", key: "K", state: "disabled" },
    { label: "Move down", key: "J", state: "disabled" },
  ],
  [
    { label: "Cut", key: "X" },
    { label: "Copy", key: "c" },
    { label: "Paste", key: "v", state: "disabled" },
  ],
  [{ label: "Delete", key: "d" }],
];

const ATTRIBUTE_MENU: MenuItem[][] = [[
  { label: "Edit the value", key: "enter", state: "hover" },
  { label: "Rename", key: "n" },
  { label: "Delete", key: "d" },
]];

const KEYS: [string, string][] = [
  ["↑ ↓", "move"],
  ["→ ←", "open, close"],
  ["enter", "edit"],
  ["/  ctrl+f", "search"],
  ["ctrl+s", "save"],
  ["x", "tree or text"],
];

const KEYS_ZH: [string, string][] = [
  ["↑ ↓", "移動"],
  ["→ ←", "展開、收合"],
  ["enter", "編輯"],
  ["/  ctrl+f", "搜尋"],
  ["ctrl+s", "存檔"],
  ["x", "文件樹或原始文字"],
];

function NodeMenu(): Markup {
  return (
    <div class="relative">
      <AppWindow width={320} height={374}>
        <Region title="Document tree" grow>
          <TreeRow depth={0} label="<catalog>" state="default" disclosure="expanded" />
          <TreeRow depth={1} label='<book id="b1">' state="selected" disclosure="collapsed" menu />
          <TreeRow depth={1} label='<book id="b2">' state="default" disclosure="collapsed" />
        </Region>
      </AppWindow>
      <div class="absolute top-16 right-2">
        <Menu groups={NODE_MENU} />
      </div>
    </div>
  );
}

/// Three Nodes side by side are selected; the last one chosen has the ⋮.
function SeveralRows(): Markup {
  return (
    <>
      <TreeRow depth={0} label="<catalog>" state="default" disclosure="expanded" />
      <TreeRow depth={1} label='<book id="b1">' state="selected" disclosure="collapsed" />
      <TreeRow depth={1} label='<book id="b2">' state="selected" disclosure="expanded" />
      <TreeRow depth={2} label="<title>" state="selected" disclosure="collapsed" />
      <TreeRow depth={2} label="<price>" state="selected" disclosure="collapsed" />
      <TreeRow depth={1} label='<book id="b3">' state="selected" disclosure="collapsed" menu />
      <TreeRow depth={1} label='<book id="b4">' state="default" disclosure="collapsed" />
    </>
  );
}

function SeveralNodes(): Markup {
  return (
    <AppWindow width={490} height={374}>
      <div class="flex min-h-0 flex-1">
        <Region title="Document tree" grow>
          <SeveralRows />
        </Region>
        <div class="w-40 shrink-0 border-l border-border">
          <Region title="Detail panel">
            <div class="px-1 py-0.5 text-label text-muted">3 selected</div>
          </Region>
        </div>
      </div>
    </AppWindow>
  );
}

function SeveralMenu(): Markup {
  return (
    <div class="relative">
      <AppWindow width={490} height={374}>
        <Region title="Document tree" grow>
          <SeveralRows />
        </Region>
      </AppWindow>
      <div class="absolute top-16 right-2">
        <Menu groups={SEVERAL_MENU} />
      </div>
    </div>
  );
}

/// A text of only spaces and line breaks shows signs.
function SpacesTree(): Markup {
  const line = <TreeRow depth={1} label="↵··" state="subtle" />;
  return (
    <AppWindow width={320} height={210}>
      <Region title="Document tree" grow>
        <TreeRow depth={0} label='<svg xml:space="preserve">' state="default" disclosure="expanded" />
        {line}
        <TreeRow depth={1} label='<circle r="4">' state="default" />
        <TreeRow depth={1} label="·" state="subtle" />
        <TreeRow depth={1} label='<rect width="8">' state="selected" menu />
        {line}
        <TreeRow depth={1} label="<text>" state="default" disclosure="collapsed" />
      </Region>
    </AppWindow>
  );
}

function AttributeMenu(): Markup {
  return (
    <div class="relative">
      <AppWindow width={320} height={374}>
        <Region title="Detail panel" grow>
          <DetailField name="tag" value="book" />
          <DetailField name="id" value="b1" menu />
          <DetailField name="lang" value="en" />
          <GhostRow label="Attribute" />
        </Region>
      </AppWindow>
      <div class="absolute top-16 right-2">
        <Menu groups={ATTRIBUTE_MENU} />
      </div>
    </div>
  );
}

function RefusedField(): Markup {
  return (
    <AppWindow width={320} height={374}>
      <Region title="Detail panel" grow>
        <DetailField name="tag" value="bo ok" editing />
        <Refusal reason="not a valid tag name" />
        <DetailField name="id" value="b1" />
        <DetailField name="lang" value="en" />
        <GhostRow label="Attribute" />
      </Region>
    </AppWindow>
  );
}

function NamePanel(props: { width?: number; children: Child }): Markup {
  return (
    <AppWindow width={props.width ?? 320} height={190}>
      <Region title="Detail panel" grow>
        <DetailField name="tag" value="book" />
        {props.children}
      </Region>
    </AppWindow>
  );
}

function KeysPanel(props: { language: "en" | "zh-TW" }): Markup {
  const chinese = props.language === "zh-TW";
  return (
    <div class="w-72 rounded-panel border border-border bg-surface p-3 font-sans shadow-menu">
      <div class="flex items-center justify-between">
        <span class="text-label font-semibold text-text">{chinese ? "按鍵" : "Keys"}</span>
        <LanguageSwitch language={props.language} />
      </div>
      <div class="mt-2">
        {(chinese ? KEYS_ZH : KEYS).map(([key, does]) => (
          <div class="flex gap-2 text-label">
            <span class="w-20 shrink-0 font-mono text-muted">{key}</span>
            <span class="text-text">{does}</span>
          </div>
        ))}
      </div>
      <div class="mt-3 flex items-end justify-between">
        <BuildLine language={props.language} />
        <Button variant="primary">{chinese ? "關閉" : "Close"}</Button>
      </div>
    </div>
  );
}

/// Which build this is, and where its source is.
function BuildLine(props: { language: "en" | "zh-TW" }): Markup {
  return (
    <div class="text-caption">
      <div class="text-accent">{props.language === "zh-TW" ? "原始碼" : "Source code"}</div>
      <div class="mt-1 font-mono text-muted">2026-12-24 · a6bc3af</div>
    </div>
  );
}

/// One control on the app's background, wide enough for its ring.
function Focused(props: { width?: string; children: Child }): Markup {
  return (
    <div class={`rounded-panel bg-surface p-3 font-sans ${props.width ?? ""}`}>
      <FocusRing>{props.children}</FocusRing>
    </div>
  );
}

export default function WebControls(): Markup {
  return (
    <Page
      title="Web page — menus, questions, focus"
      subtitle="What opens on top of the window, and how the keyboard's place is shown."
    >
      <Section title="Menus and a refused field" description="Everything a key does can be done with the mouse.">
        <Row columns={3}>
          <Figure
            title="Node menu"
            caption="From ⋮ or a right click. ⋮ shows on the selected row and under the pointer."
          >
            <NodeMenu />
          </Figure>
          <Figure
            title="Attribute menu"
            caption="A click on the name or the value edits it at once; the menu has the rest."
          >
            <AttributeMenu />
          </Figure>
          <Figure title="A field, refused" caption="The field stays open with what was typed; the reason is below it.">
            <RefusedField />
          </Figure>
        </Row>
      </Section>
      <Section
        title="The name of an Attribute"
        description="A click on the name edits the name, a click on the value the value. Each box stands where the text was."
      >
        <Row columns={3}>
          <Figure title="At rest" caption="Name left, value right. The pointer is a text cursor over both.">
            <NamePanel>
              <DetailField name="id" value="b1" />
              <DetailField name="lang" value="en" />
              <GhostRow label="Attribute" />
            </NamePanel>
          </Figure>
          <Figure title="The value, edited" caption="As until now.">
            <NamePanel>
              <DetailField name="id" value="b1" />
              <DetailField name="lang" value="en" editing />
              <GhostRow label="Attribute" />
            </NamePanel>
          </Figure>
          <Figure
            title="The name, edited"
            caption="The box is half as wide as the panel. The value moves right and stays in view; the other lines stay."
          >
            <NamePanel>
              <DetailField name="id" value="b1" />
              <NameField name="lang" value="en" />
              <GhostRow label="Attribute" />
            </NamePanel>
          </Figure>
        </Row>
        <Row columns={3}>
          <Figure
            title="A new one"
            caption="The name comes first, in the same place. Enter or Tab goes on to the value."
          >
            <NamePanel>
              <DetailField name="id" value="b1" />
              <DetailField name="lang" value="en" />
              <NameField name="year" />
            </NamePanel>
          </Figure>
          <Figure title="A name, refused" caption="The reason is below; what was typed stays.">
            <NamePanel>
              <DetailField name="id" value="b1" />
              <NameField name="la ng" value="en" />
              <Refusal reason="not a valid attribute name" />
              <GhostRow label="Attribute" />
            </NamePanel>
          </Figure>
          <Figure title="A narrow panel" caption="A long name takes more lines; a long value is cut at the edge.">
            <NamePanel width={220}>
              <DetailField name="id" value="b1" />
              <NameField name="xsi:schemaLocation" value="http://example.org/book.xsd" />
              <GhostRow label="Attribute" />
            </NamePanel>
          </Figure>
        </Row>
      </Section>
      <Section
        title="Several Nodes"
        description="Side by side in one parent, by Shift and ↑ or ↓, or Shift and a click. Any other move ends it."
      >
        <Row columns={2}>
          <Figure
            title="Three selected"
            caption="What is inside an open one is marked too: it goes along. ⋮ stays on the one chosen last."
          >
            <SeveralNodes />
          </Figure>
          <Figure title="Their menu" caption="Dim: what works on one Node only, and Paste, as nothing was copied yet.">
            <SeveralMenu />
          </Figure>
        </Row>
      </Section>
      <Section
        title="Rows of only spaces"
        description='Where spaces are content, as in many SVG files with xml:space="preserve".'
      >
        <Row columns={3}>
          <Figure title="Signs" caption="Those that Whitespace uses in the text, and ↵ for a line break.">
            <SpacesTree />
          </Figure>
        </Row>
      </Section>
      <Section
        title="Questions"
        description="In front of the window, which is dimmed as on page 08. Esc is the first button."
      >
        <Row columns={3}>
          <Figure
            title="Opening another file"
            caption="Closing the browser tab shows the browser's own question; its text cannot be changed."
          >
            <Dialog title="Save the changes?" text="books.xml has unsaved changes.">
              <Button variant="secondary">Stay</Button>
              <Button variant="secondary">Discard</Button>
              <Button variant="primary">Save</Button>
            </Dialog>
          </Figure>
          <Figure title="Saving" caption="Only where the browser can write to the file itself.">
            <Dialog title="Overwrite the file?" text="Another program changed books.xml since it was opened.">
              <Button variant="secondary">Cancel</Button>
              <Button variant="primary">Overwrite</Button>
            </Dialog>
          </Figure>
          <Figure title="From text to tree" caption="Asked when the text has changes that are not applied.">
            <Dialog title="Apply your changes?" text="The tree shows them only after that.">
              <Button variant="secondary">Keep typing</Button>
              <Button variant="secondary">Drop</Button>
              <Button variant="primary">Apply</Button>
            </Dialog>
          </Figure>
        </Row>
      </Section>
      <Section title="Messages" description="A failure is told, and Save says when it made a copy instead.">
        <Row columns={3}>
          <Figure title="The core cannot start or stopped" caption="The reason is the real one; this is an example.">
            <Dialog title="tagy has stopped" text="Out of memory. Changes since the last save are lost.">
              <Button variant="primary">Reload</Button>
            </Dialog>
          </Figure>
          <Figure title="Save in Firefox and Safari" caption="Once per file; after that the bottom row says it.">
            <Dialog
              title="Saved as a download"
              text="This browser cannot write to the file you opened. The original is unchanged."
            >
              <Button variant="primary">OK</Button>
            </Dialog>
          </Figure>
          <Figure
            title="Keys, from “?”"
            caption="Six of the keys are drawn. At the bottom: a link to the source, and the date and commit of this build."
          >
            <KeysPanel language="en" />
          </Figure>
        </Row>
      </Section>
      <Section
        title="Language"
        description="Chosen in the Keys window. Until then the page follows the browser's language."
      >
        <Row columns={3}>
          <Figure title="In English" caption="Each language is written in itself, so it is found from the other one.">
            <KeysPanel language="en" />
          </Figure>
          <Figure
            title="In Chinese"
            caption="A click changes the whole page at once, this window too, and is remembered on this device."
          >
            <KeysPanel language="zh-TW" />
          </Figure>
          <Figure title="With the keyboard" caption="Tab goes there; the arrow keys choose.">
            <Focused>
              <LanguageSwitch language="zh-TW" />
            </Focused>
          </Figure>
        </Row>
      </Section>
      <Section title="Focus" description="One ring for every control. It shows for the keyboard, not after a click.">
        <Row columns={6}>
          <Figure title="Header button">
            <Focused>
              <ToolButton label="Save" />
            </Focused>
          </Figure>
          <Figure title="Tree | Text">
            <Focused>
              <ViewSwitch view="tree" />
            </Focused>
          </Figure>
          <Figure title="Tree row">
            <Focused width="w-48">
              <TreeRow depth={0} label="<catalog>" state="selected" disclosure="expanded" />
            </Focused>
          </Figure>
          <Figure title="Attribute">
            <Focused width="w-48">
              <DetailField name="id" value="b1" />
            </Focused>
          </Figure>
          <Figure title="Field">
            <Focused>
              <InlineField value="b1" />
            </Focused>
          </Figure>
          <Figure title="Button">
            <Focused>
              <Button variant="primary">Apply</Button>
            </Focused>
          </Figure>
        </Row>
      </Section>
    </Page>
  );
}
