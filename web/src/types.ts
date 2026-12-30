// What the core gets and gives, written by hand after `crates/tagy-core` and `crates/tagy-ffi`.
// tests/core_test.ts fails when the two differ.
//
// A `Range` counts UTF-16 units of the `text` beside it, as JavaScript does.

export type NodeId = number;
export type InsertPosition = "Before" | "After" | "Inside";
export type MoveDirection = "Up" | "Down";

// Typing and moving the caret in the Raw pane are `Session.editBuffer` and `Session.moveCaret`.
export type Intent =
  | { SelectNode: NodeId }
  | { ExtendSelection: MoveDirection }
  | { SelectTo: NodeId }
  | { ToggleCollapse: NodeId }
  | "ExpandAll"
  | "CollapseAll"
  | { ExpandLevel: NodeId }
  | { CollapseLevel: NodeId }
  | { EditText: [NodeId, string] }
  | { RenameTag: [NodeId, string] }
  | { SetAttribute: [NodeId, name: string, value: string] }
  | { RemoveAttribute: [NodeId, name: string] }
  | { RenameAttribute: [NodeId, from: string, to: string] }
  | { EditComment: [NodeId, string] }
  | { EditDeclaration: [NodeId, string] }
  | { InsertNode: [NodeId, InsertPosition, markup: string] }
  | { DeleteNode: NodeId }
  | { Wrap: [NodeId, tag: string] }
  | { Unwrap: NodeId }
  | { Remark: NodeId[] }
  | { Unremark: NodeId }
  | { Move: [NodeId, MoveDirection] }
  | { MoveTo: [moved: NodeId, target: NodeId, InsertPosition] }
  | "FormatDocument"
  | { Format: NodeId }
  | "Undo"
  | "Redo"
  | { Search: string }
  | "NextMatch"
  | "PreviousMatch"
  | "ToggleFilter"
  | "ToggleComments"
  | "ShowRaw"
  | "ShowTree"
  | "Apply"
  | "Cancel"
  | "AcceptRepair"
  | "DeclineRepair"
  | "ToggleWhitespace"
  | "Lint"
  | { SelectProblem: number }
  | { FixProblem: number }
  | { ResourceLoaded: [path: string, { Ok: number[] } | { Err: ResourceError }] };

export type ResourceError = "NotFound" | "Unreadable" | "NoFiles";

export type LoadError = "UnrecognizedExtension" | "NotUtf8";

export interface Refusal {
  message: string;
}

/** Where on a row the pointer is while Nodes are dragged. */
export type DropZone = "Top" | "Middle" | "Bottom";

/** The `MoveTo` to send, and what to draw. */
export interface DropPlace {
  target: NodeId;
  position: InsertPosition;
  /** For `Inside`, the row to frame. Else the line is above this row, which can be one past the last. */
  line_row: number;
  /** How deep the dropped Nodes would be. */
  line_depth: number;
}

export interface Range {
  start: number;
  end: number;
}

export interface Snapshot {
  rows: ViewRow[];
  total_rows: number;
  selection: Selection | null;
  can_undo: boolean;
  can_redo: boolean;
  unsaved: boolean;
  search: SearchState | null;
  comments_hidden: boolean;
  problems: Problems;
  resource_request: string | null;
  raw: RawPane | null;
  repair: RepairPane | null;
}

export type ColorKind = "Tag" | "Name" | "Value" | "Mark" | "Comment" | "Declaration" | "Heading";

/** A part of a text with the color of its syntax. */
export interface Colored {
  start: number;
  end: number;
  kind: ColorKind;
}

export interface ViewRow {
  id: NodeId;
  depth: number;
  kind: ViewRowKind;
  text: string;
  /** The beginning of the text inside a closed Element of Markdown; else empty. */
  preview: string;
  matches: Range[];
  /** Of an Element, in order; another Node has one color, which its `kind` says. */
  colors: Colored[];
  fold: "Expanded" | "Collapsed" | null;
  problem: Severity | null;
}

export type Severity = "Info" | "Warning" | "Error";

/** `total` of the last check; one is due when nothing was done for a moment. */
export interface Problems {
  total: number;
  worst: Severity | null;
  current: number | null;
  check_due: boolean;
}

/** An entry of the Problems list. */
export interface Problem {
  node: NodeId;
  severity: Severity;
  message: string;
  /** `FixProblem` does something about it. */
  has_fix: boolean;
}

export type DeclarationKind = "Generic" | "YamlFrontMatter" | "TomlFrontMatter" | "LinkDefinition";
export type ViewRowKind = "Element" | { Text: { cdata: boolean } } | "Comment" | { Declaration: DeclarationKind };

export interface Selection {
  id: NodeId;
  row: number | null;
  several: Several | null;
  breadcrumb: Crumb[];
  detail: Detail;
}

/** Selected Nodes side by side; `rows` counts all rows, with those inside them. */
export interface Several {
  count: number;
  rows: Range;
}

export interface Crumb {
  id: NodeId;
  label: string;
}

export interface Detail {
  body: DetailBody;
  trailing_comment: TrailingComment | null;
}

export interface TrailingComment {
  id: NodeId;
  content: string;
}

export type DetailBody =
  | { Element: { tag: string; attributes: [name: string, value: string][] } }
  | { Text: { content: string; cdata: boolean } }
  | { Comment: { content: string } }
  | { Declaration: { kind: DeclarationKind; body: string } };

export interface SearchState {
  text: string;
  filter: boolean;
  total: number;
  current: number | null;
}

export interface RawPane {
  lines: RawLine[];
  total_lines: number;
  caret: Place;
  changed: boolean;
  whitespace_shown: boolean;
  has_tree: boolean;
}

export interface RawLine {
  text: string;
  colors: Colored[];
  selected: boolean;
  error: string | null;
}

/** The line counts from 0, the column in UTF-16 units. */
export interface Place {
  line: number;
  column: number;
}

export interface RepairPane {
  rows: RepairRow[];
  total_rows: number;
  errors: number;
  loading: boolean;
}

export type RepairRow =
  | { Error: TextError }
  | { Old: { line: number; text: string; changed: Range[] } }
  | { New: { line: number; text: string; changed: Range[] } };

/** To be shown, not to be used as a place: both count from 1, the column in characters. */
export interface TextError {
  line: number;
  column: number;
  message: string;
}
