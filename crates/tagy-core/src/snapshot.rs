//! The public `Snapshot` shape handed back by `Session::snapshot`.
//!
//! This is a strict subset of the spec's full Snapshot (§The Session seam):
//! windowed View rows, the total count, and the selection with its
//! Breadcrumb and Detail panel content.

use crate::colors::Colored;
use crate::reason::Reason;
use crate::session::InsertPosition;
pub use crate::tree::node::{DeclarationKind, NodeId};
use crate::tree::node::{LeafKind, Node, NodeKind};
use crate::tree::search;
use crate::tree::view::Row;
pub use crate::tree::view::{Fold, ViewRowKind};
use std::ops::Range;

/// Where on a View row the pointer is while Nodes are dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DropZone {
    /// Before the Node.
    Top,
    /// Inside the Element, as its last child.
    Middle,
    /// After the Node; below an open Element, before its first child.
    Bottom,
}

/// Where dragged Nodes would go: the `MoveTo` to send, and what to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DropPlace {
    pub target: NodeId,
    pub position: InsertPosition,
    /// For `Inside`, the row to frame. Else the line is above this row,
    /// which can be one past the last.
    pub line_row: usize,
    /// How deep the dropped Nodes would be.
    pub line_depth: usize,
}

/// A window of the current View rows, plus how many rows there are in total
/// (for host-side scrollbar sizing) and what is selected.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub rows: Vec<ViewRow>,
    pub total_rows: usize,
    /// `None` when nothing is selected, or the selected Node is gone.
    pub selection: Option<Selection>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// The document differs from what was loaded or last saved
    /// (`Session::mark_saved`), or something typed is not applied yet.
    pub unsaved: bool,
    /// `None` while nothing is searched for and the **Filter** is off.
    pub search: Option<SearchState>,
    pub comments_hidden: bool,
    pub problems: Problems,
    /// The path of a file the check needs. The host answers with
    /// `Intent::ResourceLoaded`; then there may be a next one.
    pub resource_request: Option<String>,
    /// While the **Raw pane** is shown in the tree's place. There are no
    /// `rows` then, and the asked range is one of its lines.
    pub raw: Option<RawPane>,
    /// While a **Repair** waits for an answer. The asked range is then one of
    /// its rows, and there is nothing else to show.
    pub repair: Option<RepairPane>,
}

/// The text of the document, or of the **Document buffer** once something
/// was typed. Offsets are bytes; a place between characters is never given.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RawPane {
    pub lines: Vec<RawLine>,
    pub total_lines: usize,
    pub caret: usize,
    pub caret_line: usize,
    /// How long the whole text is.
    pub len: usize,
    /// Something typed is not applied yet: the tree does not know of it.
    pub changed: bool,
    pub whitespace_shown: bool,
    /// `false` while the file has never parsed: there is no tree to show.
    pub has_tree: bool,
}

/// A text that is not well-formed, and the changes that make it so.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RepairPane {
    /// Those in the asked range.
    pub rows: Vec<RepairRow>,
    pub total_rows: usize,
    /// How many errors there are.
    pub errors: usize,
    /// It is the file as it was opened: there is no tree yet.
    pub loading: bool,
}

/// Every change comes after its error. Changes on the same line come once,
/// after all their errors.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RepairRow {
    Error(TextError),
    /// A line as it is, cut with `…` when it is long. `changed` is what goes.
    Old {
        line: usize,
        text: String,
        changed: Vec<Range<usize>>,
    },
    /// The line as it would be. `changed` is what comes.
    New {
        line: usize,
        text: String,
        changed: Vec<Range<usize>>,
    },
}

/// Why and where a text is not well-formed; line and column from 1.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TextError {
    pub line: usize,
    pub column: usize,
    pub reason: Reason,
}

/// One line, without its line break.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RawLine {
    /// Where the line starts.
    pub start: usize,
    pub text: String,
    /// The **Syntax colors** of `text`, in order; the rest has none.
    pub colors: Vec<Colored>,
    /// Whether the selected Node is on it. Never while the text is
    /// `changed`.
    pub selected: bool,
    /// The first error on it, found by the last `Apply` or when the file was
    /// opened.
    pub error: Option<Reason>,
}

/// The search and what it found.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SearchState {
    pub text: String,
    /// Whether only **Matches** and their ancestors are shown. Does nothing
    /// while `text` is empty.
    pub filter: bool,
    /// How many **Matches** there are.
    pub total: usize,
    /// Which of them is selected, from 0; `None` when the selected Node is
    /// none of them.
    pub current: Option<usize>,
}

/// What the last check found (`Intent::Lint`). `Session::problems` gives the
/// entries of the **Problems list**.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Problems {
    pub total: usize,
    /// The most severe of them.
    pub worst: Option<Severity>,
    /// The first one of the selected Node, from 0.
    pub current: Option<usize>,
    /// The document has changed since the last check. The host sends
    /// `Intent::Lint` when nothing was done for a moment.
    pub check_due: bool,
}

/// One entry of the **Problems list**.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Problem {
    /// Gone when it was deleted after the check.
    pub node: NodeId,
    pub severity: Severity,
    pub message: Reason,
    /// `Intent::FixProblem` does something about it.
    pub has_fix: bool,
}

/// The more severe is the greater.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// One row of the flattened Document tree. An Element row shows the tag and
/// Attributes on one line; the host truncates to its width (§View rows and
/// collapse) — `text` here is untruncated.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ViewRow {
    pub id: NodeId,
    pub depth: u32,
    pub kind: ViewRowKind,
    pub text: String,
    /// The beginning of the text inside a closed Element of Markdown, in one
    /// line; else empty.
    pub preview: String,
    /// Where in `text` the searched text is. Empty on a **Match** whose
    /// **Trailing comment** has it.
    pub matches: Vec<Range<usize>>,
    /// The **Syntax colors** of `text`, in order; the rest has none. Empty
    /// but for an Element: another Node has one color, which its `kind` says.
    pub colors: Vec<Colored>,
    /// `None` when the row has nothing to open.
    pub fold: Option<Fold>,
    /// The most severe **Problem** of the Node; of a closed one, also of
    /// all inside it.
    pub problem: Option<Severity>,
}

/// The selected Node, independent of the window the host asked for.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Selection {
    pub id: NodeId,
    /// Index among all View rows, not within the window. `None` while the
    /// Node has no row, e.g. inside a collapsed Element.
    pub row: Option<usize>,
    /// While more than one Node is selected; what the other fields
    /// tell is then the end that moves (`Intent::ExtendSelection`).
    pub several: Option<Several>,
    /// Root first, the selected Node last.
    pub breadcrumb: Vec<Crumb>,
    pub detail: Detail,
}

/// Several selected Nodes, side by side in one parent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Several {
    /// How many, without those that have no row.
    pub count: usize,
    /// Their rows among all View rows, with those inside them.
    pub rows: Range<usize>,
}

/// One Breadcrumb segment: the tag for an Element; `text`, `comment` or
/// `declaration` for a Leaf node.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Crumb {
    pub id: NodeId,
    pub label: String,
}

/// What the Detail panel shows for the selected Node.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Detail {
    pub body: DetailBody,
    /// Given for every Node kind: a Trailing comment has no row, so this is
    /// the only place it shows.
    pub trailing_comment: Option<TrailingComment>,
}

/// A **Trailing comment**; `EditComment` and `DeleteNode` take its `id`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TrailingComment {
    pub id: NodeId,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DetailBody {
    /// Attributes in source order.
    Element {
        tag: String,
        attributes: Vec<(String, String)>,
    },
    Text {
        content: String,
        cdata: bool,
    },
    Comment {
        content: String,
    },
    /// `body` excludes the delimiters: exactly what `EditDeclaration`
    /// replaces.
    Declaration {
        kind: DeclarationKind,
        body: String,
    },
}

impl ViewRow {
    pub(crate) fn new(row: &Row, node: &Node) -> Self {
        let kind = match &node.kind {
            NodeKind::Element { .. } => ViewRowKind::Element,
            NodeKind::Leaf(LeafKind::Text { cdata, .. }) => ViewRowKind::Text { cdata: *cdata },
            NodeKind::Leaf(LeafKind::Comment { .. }) => ViewRowKind::Comment,
            NodeKind::Leaf(LeafKind::Declaration { kind, .. }) => ViewRowKind::Declaration(*kind),
        };
        Self {
            id: row.id,
            depth: row.depth,
            kind,
            text: search::row_text(node),
            preview: String::new(),
            matches: Vec::new(),
            colors: search::row_colors(node),
            fold: row.fold,
            problem: None,
        }
    }
}
