//! The Session seam (§The Session seam): one Session per open document, the
//! only interface hosts use and the only seam tests drive.
//!
//! M1 supports exactly one Source format (XML, strict parse only) and two
//! read-only Intents. M2 adds the Edit pipeline and three mutating Intents
//! that never change Node count or order (§Edit pipeline). M3 adds three
//! more of the same shape — `EditComment`, `EditDeclaration`,
//! `RenameAttribute` — see `docs/plan/2026-12-07-tagy-core-m3-plan.md`. M4
//! adds the first two Intents that *do* change Node count — `InsertNode`,
//! `DeleteNode` (Node-only, no Extent yet) — see
//! `docs/plan/2026-12-07-tagy-core-m4-plan.md`. M5 adds `Wrap`/`Unwrap`
//! (single target only), reusing the same structural-replace mechanism —
//! see `docs/plan/2026-12-07-tagy-core-m5-plan.md`. M6 adds `Remark`/
//! `Unremark` — see `docs/plan/2026-12-08-tagy-core-m6-plan.md`. M7 adds
//! `Move` (up/down, same-parent swap only) — see
//! `docs/plan/2026-12-08-tagy-core-m7-plan.md`. M8 adds `copy`/`cut`, plain
//! methods rather than Intents (`Paste` needs no new code — it already is
//! `InsertNode`) — see `docs/plan/2026-12-08-tagy-core-m8-plan.md`. M9 gives
//! `DeleteNode` (and `Cut`, which calls it) Extent-awareness for Trailing
//! blank lines only — see `docs/plan/2026-12-09-tagy-core-m9-plan.md`. M10
//! adds leading comments to that same Extent-awareness — Trailing comment
//! and `Move`'s own Extent-awareness are still later work — see
//! `docs/plan/2026-12-09-tagy-core-m10-plan.md`. M11 adds `MoveTo`
//! (before/after/inside any target Node, not just a same-parent swap),
//! Node-only like `Move`'s own `Up`/`Down` — see
//! `docs/plan/2026-12-09-tagy-core-m11-plan.md`. M22 adds `Undo`/`Redo`, a
//! selection that follows every edit, and edits that keep the file's
//! layout — see `docs/plan/2026-12-23-tagy-core-m22-plan.md`. M26 adds the
//! **Raw pane** and **Repair** — see
//! `docs/plan/2026-12-23-raw-pane-repair-plan.md`. A file whose extension
//! isn't recognized is still a hard load error: real Dialect detection is
//! later work.

use crate::buffer::Buffer;
use crate::dtd::{ResourceError, Schema};
use crate::edit::{self, children_at, node_at, Doc, Edit, Kept, Refusal, Run, Splice};
use crate::format::{self, FormatStyle, Style};
use crate::history::{History, Part};
use crate::lint::{Fix, Lint};
use crate::reason::Reason;
use crate::repair::{self, Repair};
use crate::snapshot::{
    Crumb, Detail, DetailBody, Problem, Problems, RawLine, RawPane, SearchState, Selection,
    Several, Snapshot, TextError, TrailingComment, ViewRow,
};
use crate::syntax::{html, xml, SourceFormat};
use crate::tree::node::{DeclarationKind, Found, LeafKind, Node, NodeId, NodeKind};
use crate::tree::project::{self, AttributeSpans};
use crate::tree::search::{self, Search};
use crate::tree::view::{self, CollapseState, Filter, Fold, View};
use std::cell::RefCell;
use std::ops::Range;

const BOM: char = '\u{feff}';

/// The ends of the file names that open as XML, in upper or lower case.
pub const XML_FILES: [&str; 14] = [
    ".xml", ".svg", ".xhtml", ".xsd", ".xsl", ".xslt", ".wsdl", ".rss", ".atom", ".plist", ".xaml",
    ".mml", ".gpx", ".kml",
];

/// Those that open as HTML.
pub const HTML_FILES: [&str; 2] = [".html", ".htm"];

/// Those that open as Markdown.
pub const MARKDOWN_FILES: [&str; 2] = [".md", ".markdown"];

/// What an edit is worked out on. Not a method, as that would borrow the
/// whole Session.
macro_rules! doc {
    ($session:expr) => {
        Doc {
            text: &$session.text,
            nodes: &$session.nodes,
            format: $session.format,
        }
    };
}

// After the macro, which it uses.
mod markdown;
mod markdown_nodes;

/// Why `Session::load` refused a file.
#[derive(Debug, Clone)]
pub enum LoadError {
    /// `file_name` ends with none of `XML_FILES`, `HTML_FILES` and
    /// `MARKDOWN_FILES`.
    UnrecognizedExtension,
    /// The bytes given to `Session::open` are not UTF-8 text.
    NotUtf8,
}

/// M1's read-only Intents (select, toggle collapse) plus M2/M3's content-
/// only mutating Intents (§The Session seam), none of which add, remove, or
/// reorder a Node (§Edit pipeline): `EditText` targets a Text node's
/// content (CDATA included); `RenameTag` an Element's tag;
/// `SetAttribute`/`RemoveAttribute`/`RenameAttribute` an Element's
/// Attributes; `EditComment` a Comment's text; `EditDeclaration` a
/// Declaration's body. M4 adds `InsertNode`/`DeleteNode`, the first two
/// that change Node count (§Node identity: every other Node keeps its id).
/// M5 adds `Wrap`/`Unwrap` (single target only), which change Node count or
/// nesting while carrying the surviving Node(s)' ids across the shape
/// change. M6 adds `Remark`/`Unremark`, which change Node count but assign
/// fresh ids on both sides (§Node identity: "Remark gives the new Comment
/// a new ID; un-Remark gives the restored Nodes new IDs"). M7 adds `Move`
/// (same-parent swap only), which keeps both swapped Nodes' ids (and their
/// subtrees'). M11 adds `MoveTo` (before/after/inside any target Node),
/// Node-only like `Move`'s own `Up`/`Down`. M22 adds `Undo`/`Redo`;
/// search/filter and
/// `Move`'s own Extent-awareness are later work (see the M11 plan, "Not
/// in M11").
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum Intent {
    SelectNode(NodeId),
    /// Selects one more sibling with a row beside the selected Node, or one
    /// less when it goes back; nothing at the first or last. Several are
    /// always side by side, with what is between them. `DeleteNode`, `Wrap`,
    /// `Remark`, `Format`, an insert beside, `copy` and `cut` with the selected Node
    /// then act on all. Any other Intent that is done ends it, but for
    /// `FormatDocument`.
    ExtendSelection(MoveDirection),
    /// Selects from where the selection began to this Node, or to its
    /// ancestor on that level. Refused in another parent.
    SelectTo(NodeId),
    ToggleCollapse(NodeId),
    /// Opens every Element, **Mixed content** too. While the **Filter** is
    /// on, this and the next three act on what it shows, in its own state.
    ExpandAll,
    /// Closes every Element but those at the top, which stay as they are.
    CollapseAll,
    /// Opens the closed Elements of the nearest level that has any, counted
    /// from the target down.
    ExpandLevel(NodeId),
    /// Closes the target; when there is nothing to close, closes its parent
    /// and selects that. An Element at the top stays open.
    CollapseLevel(NodeId),
    EditText(NodeId, String),
    RenameTag(NodeId, String),
    SetAttribute(NodeId, String, String),
    RemoveAttribute(NodeId, String),
    RenameAttribute(NodeId, String, String),
    EditComment(NodeId, String),
    EditDeclaration(NodeId, String),
    /// Inserts `String` (parsed as markup) before, after, or inside the
    /// target Node. `Inside` always appends as the last child and targets
    /// an Element with a close tag (not self-closing). Markup beside a Node
    /// that starts its own line gets a line and indentation of its own.
    InsertNode(NodeId, InsertPosition, String),
    /// Removes the target Node and its **Extent**, with their whole lines
    /// when nothing else is on them. Refused for a document's only root
    /// Element.
    DeleteNode(NodeId),
    /// Puts a new Element, with the given tag, around the target Node
    /// (single target only — adjacent-sibling Wrap is the M5 plan's "Not in
    /// M5"). The wrapped Node keeps its id; the new wrapper Element gets a
    /// fresh one.
    Wrap(NodeId, String),
    /// Removes the target Element, keeping its children in place in order
    /// (§Node identity: each child keeps its id). Refused for a Leaf node
    /// (nothing to unwrap) or a top-level target (the M5 plan's "Open
    /// questions").
    Unwrap(NodeId),
    /// Turns one Node, or a run of adjacent siblings, into one Comment
    /// holding their own source text (§Node identity: the new Comment gets
    /// a fresh id; the replaced Node(s)' ids are not reused). Refused when
    /// the list is empty, any id does not exist, the targets do not share
    /// one parent, their indices are not a contiguous run, or the range is
    /// a top-level document's only root Element.
    Remark(Vec<NodeId>),
    /// The inverse of `Remark`: parses a target Comment's own body text as
    /// a fragment in its parent's context, replacing it with however many
    /// Nodes that parses into (§Node identity: each restored Node gets a
    /// fresh id). Refused when the target does not exist, is not a
    /// Comment, or the body does not reparse cleanly at that one point.
    Unremark(NodeId),
    /// Swaps the target Node with its nearest sibling in `direction` that
    /// is not hidden whitespace (W7) — same parent only; `MoveTo` is the
    /// into-another-parent case. Keeps both Nodes' ids (and their
    /// subtrees'); refused when the target does not exist, or has no such
    /// neighbor (already the first/last visible sibling).
    Move(NodeId, MoveDirection),
    /// Repositions `moved` before, after, or inside `target` — anywhere in
    /// the tree, not just a same-parent swap (story 53, M11). Node-only,
    /// same scope `Move`'s own `Up`/`Down` already has — `Move`'s own
    /// Extent-awareness is later work (see the M11 plan, "Not in M11").
    /// Refused when `moved` or `target` doesn't exist, when they are the
    /// same Node, when `target` is `moved` itself or one of its own
    /// descendants, when `moved` is a document's only root Element, or
    /// when `Inside` targets a Leaf node or a self-closing Element (same
    /// guard `InsertNode` has). Text of only spaces is refused beside the
    /// root Element, like any other text.
    MoveTo(NodeId, NodeId, InsertPosition),
    /// **Format** of the whole document: one child per line, indented, in
    /// every Element without text; no spaces at line ends. Only white space
    /// changes, and none where it is content. Refused when nothing would
    /// change.
    FormatDocument,
    /// The same for the target Node, from the indentation its line has.
    Format(NodeId),
    /// Takes the last edit back: text, Node ids and selection. Refused when
    /// there is nothing to undo.
    Undo,
    /// Makes the last undone edit again. Refused when there is nothing to
    /// redo.
    Redo,
    /// Finds this text in every row, open or closed, upper and lower case
    /// alike. An empty one ends the search. The selection stays.
    Search(String),
    /// Selects the next **Match** in document order; after the last comes
    /// the first. Refused when there is none.
    NextMatch,
    PreviousMatch,
    /// Shows only **Matches** and their ancestors, or everything again. Does
    /// nothing until there is a text to search for. When it hides the
    /// selected Node, the next Match is selected.
    ToggleFilter,
    /// Hides or shows every Comment. A **Trailing comment** stays in the
    /// Detail panel.
    ToggleComments,
    /// Shows the text in the tree's place, with the caret at the selected
    /// Node.
    ShowRaw,
    /// Shows the tree again. Refused while something typed is not applied:
    /// the tree shown is always that of the text.
    ShowTree,
    /// Replaces this part of the text the **Raw pane** shows, and puts the
    /// caret after it. The document stays as it is until `Apply`, and every
    /// Intent that edits it is refused until then.
    EditBuffer(Range<usize>, String),
    /// Puts the caret at an offset and selects the innermost Node there,
    /// unless something typed is not applied yet.
    MoveCaret(usize),
    /// Makes the text of the **Raw pane** the document, as one undo step.
    /// Every Node whose text is still there keeps its id. When the text does
    /// not parse, a **Repair** waits for an answer (`Snapshot::repair`) and
    /// the document stays as it is; without one to propose this is refused,
    /// with the errors marked.
    Apply,
    /// Drops what was typed since the last `Apply`.
    Cancel,
    /// Makes the repaired text the document: a new one after opening, which
    /// is not saved yet, or one undo step after an `Apply`.
    AcceptRepair,
    /// Goes to the **Raw pane** with the text as it was and its errors
    /// marked.
    DeclineRepair,
    /// Marks the spaces and tabs at the end of each line, or stops.
    ToggleWhitespace,
    /// Checks the document as it is now: what is typed but not applied is
    /// no part of it. Changes only the **Problems**.
    Lint,
    /// Selects the Node of the **Problem** with this number, from 0, and
    /// opens what is closed around it; the **Filter** shows it too. Refused
    /// when the Node was deleted after the check.
    SelectProblem(usize),
    /// The **Lint fix** for the **Problem** with this number, as one undo
    /// step. Refused when it has none, or its Node was deleted.
    FixProblem(usize),
    /// Answers `Snapshot::resource_request`: the path it gave, and the bytes
    /// of the file or why there are none. Ignored for any other path.
    ResourceLoaded(String, Result<Vec<u8>, ResourceError>),
}

impl Intent {
    /// Whether it changes the document through the tree.
    fn edits_tree(&self) -> bool {
        matches!(
            self,
            Self::EditText(..)
                | Self::RenameTag(..)
                | Self::SetAttribute(..)
                | Self::RemoveAttribute(..)
                | Self::RenameAttribute(..)
                | Self::EditComment(..)
                | Self::EditDeclaration(..)
                | Self::InsertNode(..)
                | Self::DeleteNode(..)
                | Self::Wrap(..)
                | Self::Unwrap(..)
                | Self::Remark(..)
                | Self::Unremark(..)
                | Self::Move(..)
                | Self::MoveTo(..)
                | Self::FormatDocument
                | Self::Format(..)
                | Self::FixProblem(..)
        )
    }
}

/// Where `InsertNode` places its new text relative to the target Node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum InsertPosition {
    Before,
    After,
    /// Appends as the target Element's last child.
    Inside,
}

/// Which neighbouring sibling `Move` swaps the target with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MoveDirection {
    Up,
    Down,
}

/// One open document (§Session). M1: XML, read-only. M2/M3: the six
/// content-only mutating Intents. M4: `InsertNode`/`DeleteNode`. M5:
/// `Wrap`/`Unwrap`. M6: `Remark`/`Unremark`. M7: `Move`. M8: `copy`/`cut`
/// (plain methods, not Intents). M9: `DeleteNode`/`Cut` grow
/// Extent-awareness for Trailing blank lines. M10: also leading comments.
/// M11: `MoveTo` (into another parent, Node-only).
#[derive(Debug)]
pub struct Session {
    /// Live source text: the original text with every committed edit
    /// applied. `serialize` returns it directly.
    text: String,
    format: SourceFormat,
    /// The file began with a byte order mark: `bytes` puts it back.
    bom: bool,
    nodes: Vec<Node>,
    collapse: CollapseState,
    search: Search,
    /// Waits for a text to search for: see `Session::filter`.
    filter: Option<Filter>,
    selected: Option<NodeId>,
    /// Where `selected` was last found. Only a first guess: `locate` checks
    /// that it is still there, which saves a walk through a large tree.
    selected_path: Vec<usize>,
    /// With several selected: the one the selection began at, a sibling of
    /// `selected`, which is the other end.
    anchor: Option<NodeId>,
    /// Next never-yet-used Node id (§Node identity): seeded from
    /// `project`'s Node count at `load`, only ever incremented — by the
    /// structural-replace mechanism (`InsertNode`/`DeleteNode`/`Wrap`/
    /// `Unwrap`) — never reused, even across a Node's own deletion.
    next_id: u32,
    history: History,
    /// While the **Raw pane** is shown.
    raw: Option<Buffer>,
    whitespace_shown: bool,
    /// While it waits for an answer.
    repair: Option<Repair>,
    format_style: FormatStyle,
    lint: Lint,
    /// Where the document is, as the host said: the files its DTD names are
    /// looked for beside it.
    place: String,
    schema: Schema,
    /// The View rows, from the first Snapshot that needs them until they
    /// change: listing them walks the whole tree.
    rows: RefCell<Option<Vec<view::Row>>>,
}

impl Session {
    /// `load` for the bytes of a file: they must be UTF-8, and a byte order
    /// mark is kept aside, not part of the text. `file_name` is its path, or
    /// only its name where the host knows no more.
    pub fn open(bytes: &[u8], file_name: &str) -> Result<Self, LoadError> {
        let text = std::str::from_utf8(bytes).map_err(|_| LoadError::NotUtf8)?;
        let body = text.strip_prefix(BOM);
        let mut session = Self::load(body.unwrap_or(text), file_name)?;
        session.bom = body.is_some();
        Ok(session)
    }

    /// Opens any text. One that is not well-formed has no tree yet: a
    /// **Repair** waits for an answer, or, without one to propose, the **Raw
    /// pane** shows the text with its errors marked.
    pub fn load(text: &str, file_name: &str) -> Result<Self, LoadError> {
        let name = file_name.to_ascii_lowercase();
        let is_one_of = |ends: &[&str]| ends.iter().any(|end| name.ends_with(end));
        let format = if is_one_of(&XML_FILES) {
            SourceFormat::Xml
        } else if is_one_of(&HTML_FILES) {
            SourceFormat::Html
        } else if is_one_of(&MARKDOWN_FILES) {
            SourceFormat::Markdown
        } else {
            return Err(LoadError::UnrecognizedExtension);
        };
        let mut session = Self {
            text: text.to_string(),
            format,
            bom: false,
            nodes: Vec::new(),
            collapse: CollapseState::default(),
            search: Search::default(),
            filter: None,
            selected: None,
            selected_path: Vec::new(),
            anchor: None,
            next_id: 0,
            history: History::new(),
            raw: None,
            whitespace_shown: false,
            repair: None,
            format_style: FormatStyle::default(),
            lint: Lint::default(),
            place: file_name.to_string(),
            schema: Schema::default(),
            rows: RefCell::default(),
        };
        if let Err(errors) = session.first_tree(text) {
            // The Raw pane marks them; the reason is no refusal here.
            let _ = session.propose(text, errors);
        } else if !session.has_tree() {
            // Without anything in it: only as text can it get some.
            session.raw = Some(Buffer::new(text));
        }
        Ok(session)
    }

    /// Makes `text` the document and gives it its first tree.
    fn first_tree(&mut self, text: &str) -> Result<(), xml::XmlError> {
        (self.nodes, self.next_id) = project::read(text, self.format)?;
        if self.text != text {
            self.text = text.to_string();
        }
        self.search.count_all(&mut self.nodes, &self.text);
        self.lint.due = true;
        Ok(())
    }

    /// Asks about a **Repair** of `text`, which does not parse. Without one,
    /// marks the errors in the **Raw pane** and refuses.
    fn propose(&mut self, text: &str, error: xml::XmlError) -> Result<(), Refusal> {
        let errors = repair::find(text);
        if errors.repair.is_some() {
            self.repair = errors.repair;
            return Ok(());
        }
        let first = errors.list.first();
        let reason = first.map_or(error.reason, |(_, first)| {
            Reason::AtLine(first.line, Box::new(first.reason.clone()))
        });
        self.mark(errors);
        Err(refusal(reason))
    }

    /// Shows the **Raw pane** with `errors` marked.
    fn mark(&mut self, errors: repair::Errors) {
        let list = errors.list.into_iter();
        let list = list.map(|(at, error)| (at, error.reason)).collect();
        let text = &self.text;
        self.raw.get_or_insert_with(|| Buffer::new(text)).mark(list);
    }

    fn has_tree(&self) -> bool {
        !self.nodes.is_empty()
    }

    /// Why the opened text has no tree, in source order; empty when it has
    /// one. For a host that cannot ask about a **Repair**.
    pub fn errors(&self) -> Vec<TextError> {
        if self.has_tree() || self.format != SourceFormat::Xml {
            return Vec::new();
        }
        let list = repair::find(&self.text).list.into_iter();
        list.map(|(_, error)| error).collect()
    }

    fn accept_repair(&mut self) -> Result<(), Refusal> {
        let repair = self.repair.take().ok_or_else(no_repair)?;
        let caret = self.raw.as_ref().map_or(0, Buffer::caret);
        self.apply_text(&repair.text, repair.moved(caret))
    }

    fn decline_repair(&mut self) -> Result<(), Refusal> {
        self.repair.take().ok_or_else(no_repair)?;
        let text = self
            .raw
            .as_ref()
            .map_or(&*self.text, |b| b.text(&self.text));
        let errors = repair::find(text);
        self.mark(errors);
        Ok(())
    }

    /// These entries of the **Problems list**, in document order.
    pub fn problems(&self, range: Range<usize>) -> Vec<Problem> {
        self.lint.list(range)
    }

    fn select_problem(&mut self, index: usize) -> Result<(), Refusal> {
        let id = self.lint.node(index);
        let id = id.ok_or_else(|| refusal(Reason::NoSuchNode))?;
        let path = self.locate(id)?;
        let path = self.kept(path);
        self.select(Some(id), Some(path));
        Ok(())
    }

    pub fn dispatch(&mut self, intent: Intent) -> Result<(), Refusal> {
        let keeps_several = matches!(
            intent,
            Intent::ExtendSelection(_)
                | Intent::SelectTo(_)
                | Intent::FormatDocument
                | Intent::Format(_)
                | Intent::Lint
                | Intent::ResourceLoaded(..)
        );
        // Where one of these does change the rows, that place forgets them.
        let keeps_rows = matches!(
            intent,
            Intent::SelectNode(_)
                | Intent::ExtendSelection(_)
                | Intent::SelectTo(_)
                | Intent::NextMatch
                | Intent::PreviousMatch
                | Intent::SelectProblem(_)
                | Intent::Lint
                | Intent::ResourceLoaded(..)
        );
        if !keeps_rows {
            self.rows.take();
        }
        self.perform(intent)?;
        if !keeps_several {
            self.anchor = None;
        }
        Ok(())
    }

    fn perform(&mut self, intent: Intent) -> Result<(), Refusal> {
        if self.repair.is_some() {
            let answers = matches!(intent, Intent::AcceptRepair | Intent::DeclineRepair);
            if !answers {
                return Err(refusal(Reason::AcceptOrDeclineFirst));
            }
        }
        if intent.edits_tree() {
            self.check_applied()?;
        }
        if let Intent::Unwrap(id)
        | Intent::Unremark(id)
        | Intent::Move(id, _)
        | Intent::MoveTo(id, ..)
        | Intent::InsertNode(id, InsertPosition::Inside, _) = &intent
        {
            if self.selected == Some(*id) && self.several().is_some() {
                return Err(refusal(Reason::OneNodeOnly));
            }
        }
        let intent = match intent {
            Intent::FixProblem(index) => self.lint_fix(index)?,
            _ => intent,
        };
        if self.format == SourceFormat::Markdown && intent.edits_tree() {
            return self.edit_markdown(intent);
        }
        match intent {
            Intent::ExtendSelection(direction) => self.extend_selection(direction),
            Intent::SelectTo(id) => self.select_to(id),
            Intent::SelectNode(id) => {
                self.selected_path = self.locate(id).unwrap_or_default();
                self.selected = Some(id);
                self.caret_to_selected();
                Ok(())
            }
            Intent::Lint => {
                let doctype = match self.format {
                    SourceFormat::Xml => doctype(&self.nodes, &self.text),
                    _ => None,
                };
                self.schema.update(doctype, &self.place);
                self.lint = Lint::run(doc!(self), &self.schema);
                Ok(())
            }
            Intent::ResourceLoaded(path, answer) => {
                let is_last = self.schema.loaded(path, answer, &self.place);
                if is_last && !self.lint.due {
                    self.lint = Lint::run(doc!(self), &self.schema);
                }
                Ok(())
            }
            Intent::SelectProblem(index) => self.select_problem(index),
            Intent::FixProblem(_) => unreachable!("`lint_fix` gave another Intent"),
            Intent::ToggleCollapse(id) => {
                if let Some(node) = find(&self.nodes, id) {
                    let collapsed = !self.view().is_collapsed(node);
                    // The selection never disappears into a collapsed Element.
                    let hides_selection = collapsed
                        && self
                            .selected
                            .is_some_and(|selected| find(&node.children, selected).is_some());
                    let node = (id, node.found);
                    self.set_collapsed(node, collapsed);
                    if hides_selection {
                        self.selected_path = self.locate(id).unwrap_or_default();
                        self.selected = Some(id);
                    }
                }
                Ok(())
            }
            Intent::ExpandAll => {
                self.set_all_collapsed(false);
                Ok(())
            }
            Intent::CollapseAll => {
                self.collapse_all();
                Ok(())
            }
            Intent::ExpandLevel(id) => {
                self.expand_level(id);
                Ok(())
            }
            Intent::CollapseLevel(id) => {
                self.collapse_level(id);
                Ok(())
            }
            Intent::EditText(id, new_content) => self.edit_text(id, new_content),
            Intent::RenameTag(id, new_tag) => self.rename_tag(id, new_tag),
            Intent::SetAttribute(id, name, value) => self.set_attribute(id, name, value),
            Intent::RemoveAttribute(id, name) => self.remove_attribute(id, name),
            Intent::RenameAttribute(id, old_name, new_name) => {
                self.rename_attribute(id, old_name, new_name)
            }
            Intent::EditComment(id, new_content) => self.edit_comment(id, new_content),
            Intent::EditDeclaration(id, new_content) => self.edit_declaration(id, new_content),
            Intent::InsertNode(id, position, text) => self.insert_node(id, position, text),
            Intent::DeleteNode(id) => self.delete_node(id),
            Intent::Wrap(id, tag) => self.wrap(id, tag),
            Intent::Unwrap(id) => self.unwrap(id),
            Intent::Remark(ids) => self.remark(ids),
            Intent::Unremark(id) => self.unremark(id),
            Intent::Move(..) if self.filter().is_some() => Err(refusal(Reason::EndFilterFirst)),
            Intent::Move(id, direction) => self.mv(id, direction),
            Intent::MoveTo(id, target, position) => self.move_to(id, target, position),
            Intent::FormatDocument => self.format(Vec::new(), 0..self.nodes.len(), true),
            Intent::Format(id) => {
                let (parent_path, range) = self.targets(id)?;
                self.format(parent_path, range, false)
            }
            Intent::Undo if self.undo_typed(false) => Ok(()),
            Intent::Redo if self.undo_typed(true) => Ok(()),
            Intent::Undo => {
                let caret = self.history.undo_place();
                let (selected, place) = self
                    .history
                    .undo(&mut self.text, &mut self.nodes, &self.search, self.format)
                    .ok_or_else(|| refusal(Reason::NothingToUndo))?;
                let place = place.clone();
                self.show_selected_comment(&place, selected);
                self.check();
                let path = selected.and_then(|id| edit::locate_near(&self.nodes, &place, id));
                let path = path.map(|path| self.kept(path));
                self.select(selected, path);
                self.document_changed(caret.unwrap_or_default());
                self.lint.due = true;
                Ok(())
            }
            Intent::Redo => {
                self.check_applied()?;
                let caret = self.history.redo_place();
                let (selected, place) = self
                    .history
                    .redo(&mut self.text, &mut self.nodes, &self.search, self.format)
                    .ok_or_else(|| refusal(Reason::NothingToRedo))?;
                let place = place.clone();
                self.show_selected_comment(&place, selected);
                self.check();
                let path = selected.and_then(|id| edit::locate_near(&self.nodes, &place, id));
                let path = path.map(|path| self.kept(path));
                self.select(selected, path);
                self.document_changed(caret.unwrap_or_default());
                self.lint.due = true;
                Ok(())
            }
            Intent::Search(text) => {
                if text != self.search.text() {
                    let filtered = self.filter().is_some();
                    self.search.set_text(text);
                    self.search.kept.clear();
                    self.search.count_all(&mut self.nodes, &self.text);
                    self.filter = self.filter.take().map(|_| Filter::default());
                    if filtered && self.filter().is_none() {
                        self.select_again();
                    }
                }
                Ok(())
            }
            Intent::NextMatch => self.step(true),
            Intent::PreviousMatch => self.step(false),
            Intent::ToggleFilter => {
                self.toggle_filter();
                Ok(())
            }
            Intent::ToggleComments => {
                self.hide_comments(!self.search.comments_hidden);
                Ok(())
            }
            Intent::ShowRaw => {
                if self.raw.is_none() {
                    self.raw = Some(Buffer::new(&self.text));
                    self.caret_to_selected();
                    if self.selected.is_none() {
                        self.select_at_caret();
                    }
                }
                Ok(())
            }
            Intent::ShowTree => self.show_tree(),
            Intent::EditBuffer(range, text) => {
                let buffer = self.raw.as_mut().ok_or_else(no_raw_pane)?;
                if !buffer.edit(&self.text, range, &text) {
                    return Err(refusal(Reason::NoSuchPlace));
                }
                self.select_at_caret();
                Ok(())
            }
            Intent::MoveCaret(offset) => {
                let buffer = self.raw.as_mut().ok_or_else(no_raw_pane)?;
                buffer.move_caret(&self.text, offset);
                self.select_at_caret();
                Ok(())
            }
            Intent::Apply => self.apply_buffer(),
            Intent::Cancel => {
                let buffer = self.raw.as_mut().ok_or_else(no_raw_pane)?;
                buffer.cancel(&self.text);
                if !self.has_tree() && self.format == SourceFormat::Xml {
                    self.mark(repair::find(&self.text));
                }
                self.select_at_caret();
                Ok(())
            }
            Intent::AcceptRepair => self.accept_repair(),
            Intent::DeclineRepair => self.decline_repair(),
            Intent::ToggleWhitespace => {
                self.whitespace_shown = !self.whitespace_shown;
                Ok(())
            }
        }
    }

    /// While several Nodes are selected: the path of their parent, and which
    /// of its children they are.
    fn several(&self) -> Option<(&[usize], Range<usize>)> {
        let anchor = self.anchor?;
        let (&index, parent_path) = self.selected_path.split_last()?;
        let siblings = children_at(&self.nodes, parent_path);
        let began = siblings.iter().position(|node| node.id == anchor)?;
        Some((parent_path, began.min(index)..began.max(index) + 1))
    }

    /// What an Intent for `id` acts on: all selected Nodes when it is one of
    /// several, as [`Self::several`] gives them.
    fn targets(&self, id: NodeId) -> Result<(Vec<usize>, Range<usize>), Refusal> {
        if self.selected == Some(id) {
            if let Some((parent_path, range)) = self.several() {
                return Ok((parent_path.to_vec(), range));
            }
        }
        let mut path = self.locate(id)?;
        let index = path.pop().expect("path to a Node is never empty");
        Ok((path, index..index + 1))
    }

    fn extend_selection(&mut self, direction: MoveDirection) -> Result<(), Refusal> {
        let id = self.selected.ok_or_else(|| refusal(Reason::NoSuchNode))?;
        let mut path = self.locate(id)?;
        let index = path.pop().expect("path to a Node is never empty");
        let siblings = children_at(&self.nodes, &path);
        let next = match direction {
            MoveDirection::Up => (0..index).rev().find(|&i| self.has_row(siblings, i)),
            MoveDirection::Down => (index + 1..siblings.len()).find(|&i| self.has_row(siblings, i)),
        };
        match next {
            Some(next) => self.select_up_to(path, index, next),
            None => Ok(()),
        }
    }

    fn select_to(&mut self, id: NodeId) -> Result<(), Refusal> {
        let selected = self.selected.ok_or_else(|| refusal(Reason::NoSuchNode))?;
        let mut path = self.locate(selected)?;
        let index = path.pop().expect("path to a Node is never empty");
        let to = self.locate(id)?;
        match to.strip_prefix(path.as_slice()) {
            Some([next, ..]) => self.select_up_to(path, index, *next),
            _ => Err(refusal(Reason::OtherParent)),
        }
    }

    /// Moves the end of the selection from the child `index` to `next`, but
    /// not past a sibling that the **Filter** hides: nobody would see that it
    /// is selected too.
    fn select_up_to(
        &mut self,
        mut parent_path: Vec<usize>,
        index: usize,
        next: usize,
    ) -> Result<(), Refusal> {
        let siblings = children_at(&self.nodes, &parent_path);
        if let Some(filter) = self.filter() {
            let whole = (!parent_path.is_empty())
                .then(|| node_at(&self.nodes, &parent_path))
                .is_some_and(|parent| filter.is_whole(parent));
            let is_hidden =
                |i: usize| self.has_row(siblings, i) && !whole && !siblings[i].found.in_filter();
            if (index.min(next)..=index.max(next)).any(is_hidden) {
                return Err(refusal(Reason::EndFilterFirst));
            }
        }
        let (from, to) = (siblings[index].id, siblings[next].id);
        self.anchor = self.anchor.or(Some(from)).filter(|&anchor| anchor != to);
        self.selected = Some(to);
        parent_path.push(next);
        self.selected_path = parent_path;
        Ok(())
    }

    /// Refuses while something typed in the **Raw pane** is not applied.
    fn check_applied(&self) -> Result<(), Refusal> {
        match &self.raw {
            Some(buffer) if buffer.is_changed() => Err(refusal(Reason::ApplyFirst)),
            _ => Ok(()),
        }
    }

    fn show_tree(&mut self) -> Result<(), Refusal> {
        self.check_applied()?;
        if !self.has_tree() {
            return Err(refusal(Reason::NoTree));
        }
        self.raw = None;
        // The Raw pane selects Nodes without opening the tree around them.
        if let Some(path) = self.selected.and_then(|id| self.locate(id).ok()) {
            let path = match self.is_shown(&path) {
                true => path,
                false => self.kept(path),
            };
            self.select(self.selected, Some(path));
        }
        Ok(())
    }

    /// `Undo`, or `Redo` when `again`, of what was typed since the last
    /// `Apply`. `false` when there is nothing: then it is the document's turn.
    fn undo_typed(&mut self, again: bool) -> bool {
        let Some(buffer) = &mut self.raw else {
            return false;
        };
        let done = match again {
            true => buffer.redo(&self.text),
            false => buffer.undo(&self.text),
        };
        if done {
            self.select_at_caret();
        }
        done
    }

    fn apply_buffer(&mut self) -> Result<(), Refusal> {
        let buffer = self.raw.as_ref().ok_or_else(no_raw_pane)?;
        let new_text = buffer.text(&self.text).to_string();
        self.apply_text(&new_text, buffer.caret())
    }

    /// Makes `new_text` the document, with the caret of the **Raw pane** at
    /// `caret`.
    fn apply_text(&mut self, new_text: &str, caret: usize) -> Result<(), Refusal> {
        if !self.has_tree() {
            if let Err(error) = self.first_tree(new_text) {
                return self.propose(new_text, error);
            }
            // The text before it has no tree to go back to.
            self.history = History::never_saved();
            self.document_changed(caret);
            return Ok(());
        }
        let edit = edit::apply_text(doc!(self), new_text, &mut self.next_id);
        let edit = match edit {
            Ok(Some(edit)) => edit,
            Ok(None) => {
                self.document_changed(caret);
                return Ok(());
            }
            Err(error) => return self.propose(new_text, error),
        };
        let part = Part::make(&mut self.text, &mut self.nodes, &self.search, edit);
        let path = self.path_at(caret);
        let path = path.map(|path| self.kept(path));
        let selected = path.map(|path| node_at(&self.nodes, &path).id);
        self.finish(vec![part], true, selected);
        self.caret_to(caret);
        Ok(())
    }

    /// Shows the document again in the **Raw pane**.
    fn reset_raw(&mut self) {
        if let Some(buffer) = &mut self.raw {
            buffer.reset(&self.text);
        }
    }

    fn document_changed(&mut self, caret: usize) {
        self.reset_raw();
        self.caret_to(caret);
    }

    /// Puts the caret of the **Raw pane** at `caret` and selects the Node
    /// there.
    fn caret_to(&mut self, caret: usize) {
        if let Some(buffer) = &mut self.raw {
            buffer.move_caret(&self.text, caret);
            self.select_at_caret();
        }
    }

    /// Puts the caret of the **Raw pane** at the start of the selected Node.
    fn caret_to_selected(&mut self) {
        if self.check_applied().is_err() {
            return;
        }
        let path = self.selected.and_then(|id| self.locate(id).ok());
        if let (Some(buffer), Some(path)) = (&mut self.raw, path) {
            let start = node_at(&self.nodes, &path).span.start;
            buffer.move_caret(&self.text, start);
        }
    }

    /// Selects the Node the caret of the **Raw pane** is in. Its ancestors
    /// stay closed until the tree is shown: going through the text would
    /// open them all.
    fn select_at_caret(&mut self) {
        let Some(buffer) = self.raw.as_ref().filter(|_| self.check_applied().is_ok()) else {
            return;
        };
        if let Some(path) = self.path_at(buffer.caret()) {
            self.selected = Some(node_at(&self.nodes, &path).id);
            self.selected_path = path;
        }
    }

    /// The innermost Node at `offset`. In the blank part of a line it is the
    /// one that starts on that line, or ends there; on an empty line the
    /// parent. `None` where there is only blank text beside the root.
    fn path_at(&self, offset: usize) -> Option<Vec<usize>> {
        let line_start = self.text[..offset].rfind('\n').map_or(0, |i| i + 1);
        let before = self.text[line_start..offset].trim_end();
        let is_blank = |path: &Vec<usize>| {
            let node = node_at(&self.nodes, path);
            edit::is_blank(node) || edit::is_hidden_whitespace(node)
        };
        let here = edit::path_at(&self.nodes, offset);
        let place = match here {
            Some(path) if !is_blank(&path) => return self.owner(path),
            _ if before.is_empty() => {
                let rest = &self.text[offset..];
                offset + rest.len() - rest.trim_start_matches([' ', '\t']).len()
            }
            _ => {
                let last = before.chars().next_back().map_or(0, char::len_utf8);
                line_start + before.len() - last
            }
        };
        let mut path = edit::path_at(&self.nodes, place).or(here)?;
        if is_blank(&path) {
            path.pop();
        }
        self.owner(path)
    }

    /// `path`, or that of the Node whose **Trailing comment** it is.
    fn owner(&self, mut path: Vec<usize>) -> Option<Vec<usize>> {
        let index = path.pop()?;
        let siblings = children_at(&self.nodes, &path);
        path.push(edit::widen_for_preceding_comment(
            siblings, &self.text, index,
        ));
        Some(path)
    }

    /// `NextMatch` and `PreviousMatch`.
    fn step(&mut self, forward: bool) -> Result<(), Refusal> {
        let total = search::total(&self.nodes);
        if total == 0 {
            return Err(refusal(Reason::NoMatch));
        }
        let path = self.selected.and_then(|id| self.locate(id).ok());
        let number = match (path, forward) {
            (Some(path), true) => {
                let on_one = node_at(&self.nodes, &path).found.matches();
                search::before(&self.nodes, &path) + usize::from(on_one)
            }
            (Some(path), false) => search::before(&self.nodes, &path) + total - 1,
            (None, true) => 0,
            (None, false) => total - 1,
        };
        let path = search::nth(&self.nodes, number % total).expect("one of the total");
        self.select(Some(node_at(&self.nodes, &path).id), Some(path));
        Ok(())
    }

    /// The **Filter**, while it is on and there is a text to search for.
    fn filter(&self) -> Option<&Filter> {
        self.filter.as_ref().filter(|_| self.search.is_on())
    }

    fn view(&self) -> View<'_> {
        View {
            text: &self.text,
            format: self.format,
            collapse: &self.collapse,
            comments_hidden: self.search.comments_hidden,
            filter: self.filter(),
        }
    }

    fn set_collapsed(&mut self, node: (NodeId, Found), collapsed: bool) {
        self.rows.take();
        match &mut self.filter {
            Some(filter) if self.search.is_on() => filter.set(node, collapsed),
            _ => self.collapse.set(node.0, collapsed),
        }
    }

    fn set_all_collapsed(&mut self, collapsed: bool) {
        match &mut self.filter {
            Some(filter) if self.search.is_on() => filter.set_all(collapsed),
            _ => self.collapse.set_all(collapsed),
        }
    }

    fn collapse_all(&mut self) {
        let view = self.view();
        let top: Vec<_> = self
            .nodes
            .iter()
            .map(|node| ((node.id, node.found), view.is_collapsed(node)))
            .collect();
        self.set_all_collapsed(true);
        for (node, collapsed) in top {
            self.set_collapsed(node, collapsed);
        }
        // The selection never disappears into a collapsed Element.
        let path = self.selected.and_then(|id| self.locate(id).ok());
        if let Some(path) = path.filter(|path| path.len() > 2) {
            let shown = path[..2].to_vec();
            self.select(Some(node_at(&self.nodes, &shown).id), Some(shown));
        }
    }

    fn expand_level(&mut self, id: NodeId) {
        let view = self.view();
        let mut level: Vec<&Node> = find(&self.nodes, id).into_iter().collect();
        let mut closed = Vec::new();
        while closed.is_empty() && !level.is_empty() {
            closed = level
                .iter()
                .filter(|node| view.can_open(node))
                .map(|node| (node.id, node.found))
                .collect();
            level = level.iter().flat_map(|node| &node.children).collect();
        }
        for node in closed {
            self.set_collapsed(node, false);
        }
    }

    fn collapse_level(&mut self, id: NodeId) {
        let Ok(mut path) = self.locate(id) else {
            return;
        };
        if view::fold(node_at(&self.nodes, &path), &self.view()) != Some(Fold::Expanded) {
            path.pop();
        }
        if path.len() < 2 {
            return;
        }
        let node = node_at(&self.nodes, &path);
        let (id, found) = (node.id, node.found);
        self.set_collapsed((id, found), true);
        self.select(Some(id), Some(path));
    }

    fn toggle_filter(&mut self) {
        if self.filter.take().is_none() {
            self.filter = Some(Filter::default());
            let path = self.selected.and_then(|id| self.locate(id).ok());
            if self.search.is_on() && !path.is_some_and(|path| self.is_shown(&path)) {
                // Without a Match there is nothing to select.
                let _ = self.step(true);
            }
        } else {
            if !self.search.kept.is_empty() {
                self.search.kept.clear();
                self.search.count_all(&mut self.nodes, &self.text);
            }
            self.select_again();
        }
    }

    /// Opens what is closed around the selected Node.
    fn select_again(&mut self) {
        let path = self.selected.and_then(|id| self.locate(id).ok());
        self.select(self.selected, path);
    }

    /// Whether the **Filter** leaves the Node at `path` its row.
    fn is_shown(&self, path: &[usize]) -> bool {
        let Some(filter) = self.filter() else {
            return true;
        };
        let mut siblings = &self.nodes;
        let mut whole = false;
        path.iter().all(|&index| {
            let node = &siblings[index];
            let shown = whole || node.found.in_filter();
            (siblings, whole) = (&node.children, filter.is_whole(node));
            shown
        })
    }

    /// `path`, or the next **Match** when the **Filter** hides that Node.
    /// Without any Match it is shown after all: something must be selected.
    fn shown_from(&mut self, path: Vec<usize>) -> Vec<usize> {
        if self.is_shown(&path) {
            return path;
        }
        let total = search::total(&self.nodes);
        if total == 0 {
            self.search.keep(&mut self.nodes, &self.text, &path);
            return path;
        }
        let number = search::before(&self.nodes, &path) % total;
        search::nth(&self.nodes, number).expect("one of the total")
    }

    /// A selected Comment gives the selection to the next sibling with a
    /// row, else the previous one, else the parent.
    fn hide_comments(&mut self, hide: bool) {
        self.search.comments_hidden = hide;
        if self.search.is_on() {
            self.search.count_all(&mut self.nodes, &self.text);
        }
        if !hide {
            return;
        }
        let Some(mut path) = self.selected.and_then(|id| self.locate(id).ok()) else {
            return;
        };
        if edit::is_comment(node_at(&self.nodes, &path)) {
            let index = path.pop().expect("path to a Node is never empty");
            let siblings = children_at(&self.nodes, &path);
            let near = (index..siblings.len())
                .chain((0..index).rev())
                .find(|&i| self.has_row(siblings, i));
            path.extend(near);
        }
        let path = self.shown_from(path);
        self.select(Some(node_at(&self.nodes, &path).id), Some(path));
    }

    /// Shows all Comments again when an edit ends on one with a row.
    fn show_selected_comment(&mut self, place: &Run, selected: Option<NodeId>) {
        if !self.search.comments_hidden {
            return;
        }
        let path = selected.and_then(|id| edit::locate_near(&self.nodes, place, id));
        let Some((&index, parent_path)) = path.as_ref().and_then(|path| path.split_last()) else {
            return;
        };
        let siblings = children_at(&self.nodes, parent_path);
        if edit::is_comment(&siblings[index]) && view::has_row(siblings, index, &self.text, false) {
            self.hide_comments(false);
        }
    }

    /// Tells the Session that the host has written `serialize`'s text to
    /// disk: `Snapshot::unsaved` is false until the next edit, and again
    /// whenever undo or redo leads back here.
    pub fn mark_saved(&mut self) {
        self.history.mark_saved();
    }

    /// Makes `edit` and selects `selected`, or the nearest
    /// Node that has a View row.
    fn commit(&mut self, edit: Edit, selected: Option<NodeId>) {
        if self.filter().is_some() {
            let old = &children_at(&self.nodes, &edit.run.parent_path)[edit.run.range.clone()];
            let is_new = |id: &NodeId| old.iter().all(|node| node.id != *id);
            let new = edit.nodes.iter().map(|node| node.id).filter(is_new);
            self.search.kept.extend(new);
        }
        let part = Part::make(&mut self.text, &mut self.nodes, &self.search, edit);
        let changed = part.changes_something();
        self.finish(vec![part], changed, selected);
    }

    /// Every edit ends here, when it has been made in `parts`. It is one undo
    /// step, unless neither the text nor any id has `changed`.
    fn finish(&mut self, parts: Vec<Part>, changed: bool, selected: Option<NodeId>) {
        self.rows.take();
        self.check();
        self.reset_raw();
        let place = parts[parts.len() - 1].place();
        self.show_selected_comment(place, selected);
        let path = selected.and_then(|id| self.visible(place, id));
        // Otherwise a neighbor of what was taken away.
        let edited =
            selected == self.selected || selected.is_some_and(|id| self.search.kept.contains(&id));
        let path = path.map(|path| match edited {
            true => self.kept(path),
            false => self.shown_from(path),
        });
        let selected = path.as_ref().map(|path| node_at(&self.nodes, path).id);
        if changed {
            self.lint.due = true;
            self.history.record(parts, self.selected, selected);
        }
        self.select(selected, path);
    }

    /// The path of `id` itself when it gives a View row; for a **Trailing
    /// comment**, of the Node it belongs to; for hidden whitespace, of the next
    /// sibling that gives a row, else the previous one, else the parent. `None`
    /// when there is no such Node. Fastest when `id` is close to `place`.
    fn visible(&self, place: &Run, id: NodeId) -> Option<Vec<usize>> {
        let mut path = edit::locate_near(&self.nodes, place, id)?;
        let index = path.pop()?;
        let siblings = children_at(&self.nodes, &path);
        let next = if edit::is_comment(&siblings[index]) {
            index..index + 1
        } else {
            index..siblings.len()
        };
        let near = next
            .chain((0..index).rev())
            .find(|&i| self.has_row(siblings, i));
        path.extend(near);
        (!path.is_empty()).then_some(path)
    }

    /// `path`, to a Node that is edited or new: the **Filter** shows it until
    /// the search changes.
    fn kept(&mut self, path: Vec<usize>) -> Vec<usize> {
        if self.filter().is_some() {
            self.rows.take();
            self.search.keep(&mut self.nodes, &self.text, &path);
        }
        path
    }

    /// After every change, in debug builds only: it takes as long as a load.
    fn check(&self) {
        debug_assert!(
            edit::matches_text(doc!(self)),
            "the tree is not what the text parses to: {}",
            self.text
        );
        debug_assert!(
            self.search.is_counted(&self.nodes, &self.text),
            "the matches are not those a new search finds"
        );
    }

    /// Selects `id`, which is at `path`, and opens every collapsed Element
    /// around it, or puts the caret of the **Raw pane** there.
    fn select(&mut self, id: Option<NodeId>, path: Option<Vec<usize>>) {
        self.selected = id;
        self.selected_path = path.unwrap_or_default();
        if self.raw.is_some() {
            self.caret_to_selected();
            return;
        }
        for depth in 1..self.selected_path.len() {
            let ancestor = node_at(&self.nodes, &self.selected_path[..depth]);
            if self.view().is_collapsed(ancestor) {
                let ancestor = (ancestor.id, ancestor.found);
                self.set_collapsed(ancestor, false);
            }
        }
    }

    fn has_row(&self, siblings: &[Node], index: usize) -> bool {
        view::has_row(siblings, index, &self.text, self.search.comments_hidden)
    }

    /// Where `id` is; found at once when it is the selected Node.
    fn locate(&self, id: NodeId) -> Result<Vec<usize>, Refusal> {
        if edit::is_at(&self.nodes, &self.selected_path, id) {
            return Ok(self.selected_path.clone());
        }
        edit::locate(&self.nodes, id).ok_or_else(|| refusal(Reason::NoSuchNode))
    }

    /// What to select once `edit` has taken away the siblings `gone`: the
    /// selection itself if it is still there, else the next sibling with a
    /// View row, else the previous one, else the parent. A sibling the
    /// **Filter** hides comes last: `finish` goes on from there.
    fn selection_after_removal(&self, edit: &Edit, gone: Range<usize>) -> Option<NodeId> {
        let selected = self.selected?;
        let siblings = children_at(&self.nodes, &edit.run.parent_path);
        let stays = |id: NodeId| {
            find(&siblings[edit.run.range.clone()], id).is_none() || find(&edit.nodes, id).is_some()
        };
        if stays(selected) {
            return Some(selected);
        }
        let path = &edit.run.parent_path;
        let parent = (!path.is_empty()).then(|| node_at(&self.nodes, path));
        let all_shown = self
            .filter()
            .is_none_or(|filter| parent.is_some_and(|parent| filter.is_whole(parent)));
        let near = |hidden_too: bool| {
            (gone.end..siblings.len())
                .chain((0..gone.start).rev())
                .filter(|&i| self.has_row(siblings, i))
                .filter(|&i| hidden_too || siblings[i].found.in_filter())
                .map(|i| siblings[i].id)
                .find(|&id| stays(id))
        };
        near(all_shown)
            .or(parent.map(|parent| parent.id))
            .or_else(|| near(true))
    }

    /// `EditText`: replaces a Text node's (CDATA included) content span.
    /// Refused when the Node isn't a Text node, when new CDATA content would
    /// contain `]]>` (§CDATA — checked up front, since that's always wrong),
    /// or when the result doesn't reparse into the same tree shape.
    fn edit_text(&mut self, id: NodeId, new_content: String) -> Result<(), Refusal> {
        let path = self.locate(id)?;
        let NodeKind::Leaf(LeafKind::Text { cdata, span, .. }) = &node_at(&self.nodes, &path).kind
        else {
            return Err(refusal(Reason::Internal(
                "EditText targets a Text node".into(),
            )));
        };
        let (span, is_cdata) = (span.clone(), *cdata);
        if is_cdata && new_content.contains("]]>") {
            return Err(refusal(Reason::CdataEnd));
        }
        let has_lt = !is_cdata && new_content.contains('<');
        if has_lt && self.format == SourceFormat::Xml {
            return Err(refusal(Reason::WriteLt));
        }
        if !is_cdata && new_content.is_empty() {
            return Err(refusal(Reason::EmptyText));
        }
        // In HTML a `<` can also be a text, as in `a < b` or in a script.
        let markup = has_lt.then(|| match path.split_last() {
            Some((_, parent)) if !parent.is_empty() => match &node_at(&self.nodes, parent).kind {
                NodeKind::Element { tag, .. } if html::is_text_only(tag) => {
                    Reason::EndsText(tag.clone())
                }
                _ => Reason::WriteLt,
            },
            _ => Reason::WriteLt,
        });
        self.edit_content(&path, span, new_content, |old, new| match (old, new) {
            (
                NodeKind::Leaf(LeafKind::Text { cdata: oc, .. }),
                NodeKind::Leaf(LeafKind::Text { cdata: nc, .. }),
            ) if oc == nc => Ok(()),
            _ => Err(Reason::Internal(
                "EditText must keep the Node a Text node with the same CDATA-ness".into(),
            )),
        })
        .map_err(|refused| markup.map_or(refused, refusal))
    }

    /// Shared by the three Intents that replace a Leaf node's content span;
    /// `allow` is [`edit::apply`]'s.
    fn edit_content(
        &mut self,
        path: &[usize],
        range: Range<usize>,
        text: String,
        allow: impl Fn(&NodeKind, &NodeKind) -> Result<(), Reason>,
    ) -> Result<(), Refusal> {
        let splices = vec![Splice { range, text }];
        let edit = edit::apply(doc!(self), path, false, splices, allow)?;
        self.commit(edit, self.selected);
        Ok(())
    }

    /// What the **Lint fix** of the **Problem** with this number does.
    fn lint_fix(&self, index: usize) -> Result<Intent, Refusal> {
        let fix = self.lint.fix(index).ok_or_else(|| refusal(Reason::NoFix))?;
        let id = self.lint.node(index).expect("it has a fix");
        Ok(match fix {
            Fix::RenameTag(tag) => Intent::RenameTag(id, tag),
            Fix::SetLevel(level) => Intent::SetAttribute(id, "level".into(), level.to_string()),
        })
    }

    /// `RenameTag`: replaces an Element's open (and, unless self-closing,
    /// close) tag Name span. Refused when the Node isn't an Element, or the
    /// new name doesn't reparse into a valid tag — no separate Name-validity
    /// check duplicated outside that one reparse-and-compare mechanism.
    fn rename_tag(&mut self, id: NodeId, new_tag: String) -> Result<(), Refusal> {
        let path = self.locate(id)?;
        let NodeKind::Element {
            open_tag_name_span,
            close_tag_name_span,
            ..
        } = &node_at(&self.nodes, &path).kind
        else {
            return Err(refusal(Reason::Internal(
                "RenameTag targets an Element".into(),
            )));
        };
        self.check_tag(&new_tag)?;
        let splices = std::iter::once(open_tag_name_span)
            .chain(close_tag_name_span)
            .map(|range| Splice {
                range: range.clone(),
                text: new_tag.clone(),
            })
            .collect();
        let allow = |old: &NodeKind, new: &NodeKind| match (old, new) {
            (
                NodeKind::Element {
                    attributes: oa,
                    close_tag_name_span: oc,
                    ..
                },
                NodeKind::Element {
                    tag: nt,
                    attributes: na,
                    close_tag_name_span: nc,
                    ..
                },
            ) if oa == na && nt == &new_tag && oc.is_some() == nc.is_some() => Ok(()),
            _ => Err(Reason::ChangesAround),
        };
        // In HTML the tag says how what is inside is read.
        let tags_only = self.format == SourceFormat::Xml;
        let edit = edit::apply(doc!(self), &path, tags_only, splices, allow)?;
        self.commit(edit, self.selected);
        Ok(())
    }

    /// `SetAttribute`: adds the Attribute when absent, edits its value when
    /// present. A value keeps its quote character unless it contains it;
    /// one with both kinds is refused. A new Attribute goes last, after the
    /// same whitespace as the one before it.
    fn set_attribute(&mut self, id: NodeId, name: String, value: String) -> Result<(), Refusal> {
        let (path, mut attributes, spans, name_end) = self.attributes_of(id, "SetAttribute")?;
        self.check_attribute(&name)?;
        let index = attributes.iter().position(|(n, _)| self.is_same(n, &name));
        if index.is_some_and(|i| attributes[i].1 == value) {
            return Ok(());
        }
        let quote = match index {
            Some(i) if self.text[spans[i].value.clone()].starts_with('\'') => '\'',
            _ => '"',
        };
        let quote = match (value.contains('"'), value.contains('\'')) {
            (true, true) => return Err(refusal(Reason::BothQuotes)),
            (true, false) => '\'',
            (false, true) => '"',
            (false, false) => quote,
        };
        let quoted = format!("{quote}{value}{quote}");
        let with_equals = |spans: &AttributeSpans| match spans.has_equals {
            true => quoted.clone(),
            false => format!("={quoted}"),
        };
        let replacement = match index {
            Some(i) => {
                attributes[i].1 = value;
                (spans[i].value.clone(), with_equals(&spans[i]))
            }
            None => {
                let end = spans.last().map_or(name_end, |last| last.value.end);
                let space = spans.last().map_or(" ", |last| {
                    let before = &self.text[..last.name.start];
                    match &before[before.trim_end().len()..] {
                        // HTML does not need one.
                        "" => " ",
                        space => space,
                    }
                });
                // A value may follow `=` after a space.
                let no_value = spans
                    .last()
                    .filter(|last| last.has_equals && last.value.is_empty());
                let before = no_value.map_or("", |_| "\"\"");
                let added = format!("{before}{space}{name}={quoted}");
                attributes.push((name, value));
                (end..end, added)
            }
        };
        self.edit_open_tag(&path, replacement, attributes, "SetAttribute")
    }

    /// `RemoveAttribute`: drops the Attribute and the whitespace before it
    /// (a no-op, not a Refusal, if it is already absent).
    fn remove_attribute(&mut self, id: NodeId, name: String) -> Result<(), Refusal> {
        let (path, mut attributes, spans, _) = self.attributes_of(id, "RemoveAttribute")?;
        let Some(index) = attributes.iter().position(|(n, _)| self.is_same(n, &name)) else {
            return Ok(());
        };
        attributes.remove(index);
        let start = self.text[..spans[index].name.start].trim_end().len();
        let removed = start..spans[index].value.end;
        self.edit_open_tag(
            &path,
            (removed, String::new()),
            attributes,
            "RemoveAttribute",
        )
    }

    /// `RenameAttribute`: keeps the Attribute's value, changes only its
    /// name. Refused when the Node isn't an Element, the old name is
    /// absent, or the new name is already present on the Element (a
    /// collision would silently drop the colliding value — refused instead,
    /// see the M3 plan's "Open questions"). Renaming a name to itself is a
    /// no-op, not a collision.
    fn rename_attribute(
        &mut self,
        id: NodeId,
        old_name: String,
        new_name: String,
    ) -> Result<(), Refusal> {
        let (path, mut attributes, spans, _) = self.attributes_of(id, "RenameAttribute")?;
        let Some(index) = attributes
            .iter()
            .position(|(n, _)| self.is_same(n, &old_name))
        else {
            return Err(refusal(Reason::NoSuchAttribute(old_name)));
        };
        self.check_attribute(&new_name)?;
        let others = attributes.iter().enumerate().filter(|(i, _)| *i != index);
        if others
            .into_iter()
            .any(|(_, (n, _))| self.is_same(n, &new_name))
            && !self.is_same(&old_name, &new_name)
        {
            return Err(refusal(Reason::AttributeExists(new_name)));
        }
        attributes[index].0 = new_name.clone();
        self.edit_open_tag(
            &path,
            (spans[index].name.clone(), new_name),
            attributes,
            "RenameAttribute",
        )
    }

    /// Where an Element is, its Attributes, where each one is in the text, and where
    /// its open tag's Name ends — or a Refusal naming `intent_name`.
    fn attributes_of(
        &self,
        id: NodeId,
        intent_name: &'static str,
    ) -> Result<OpenTagAttributes, Refusal> {
        let path = self.locate(id)?;
        let NodeKind::Element {
            attributes,
            open_tag_span,
            open_tag_name_span,
            ..
        } = &node_at(&self.nodes, &path).kind
        else {
            return Err(refusal(Reason::Internal(format!(
                "{intent_name} targets an Element"
            ))));
        };
        let spans = project::attribute_spans(&self.text, open_tag_span.clone(), self.format);
        Ok((path, attributes.clone(), spans, open_tag_name_span.end))
    }

    /// Shared by the three Attribute Intents: makes the one replacement and
    /// confirms the target Element kept its tag and ended up with exactly
    /// `attributes`.
    fn edit_open_tag(
        &mut self,
        path: &[usize],
        (range, text): (Range<usize>, String),
        attributes: Vec<(String, String)>,
        intent_name: &'static str,
    ) -> Result<(), Refusal> {
        let allow = |old: &NodeKind, new: &NodeKind| match (old, new) {
            (
                NodeKind::Element { tag: ot, .. },
                NodeKind::Element {
                    tag: nt,
                    attributes: na,
                    ..
                },
            ) if ot == nt && na == &attributes => Ok(()),
            _ => Err(Reason::Internal(format!(
                "{intent_name} must keep the Node an Element with the same tag"
            ))),
        };
        let splices = vec![Splice { range, text }];
        let edit = edit::apply(doc!(self), path, true, splices, allow)?;
        self.commit(edit, self.selected);
        Ok(())
    }

    /// `EditComment`: replaces a Comment's text span. Refused when the Node
    /// isn't a Comment, or when the new text would contain `--` (§Comments
    /// and Remark — checked up front, since that's always wrong inside an
    /// XML comment, the same shape `edit_text` uses for CDATA's `]]>`).
    fn edit_comment(&mut self, id: NodeId, new_content: String) -> Result<(), Refusal> {
        let path = self.locate(id)?;
        let NodeKind::Leaf(LeafKind::Comment { span, .. }) = &node_at(&self.nodes, &path).kind
        else {
            return Err(refusal(Reason::Internal(
                "EditComment targets a Comment".into(),
            )));
        };
        match self.format {
            SourceFormat::Xml if new_content.contains("--") || new_content.ends_with('-') => {
                return Err(refusal(Reason::BadComment));
            }
            SourceFormat::Html if !html::is_comment(&format!("<!--{new_content}-->")) => {
                return Err(refusal(Reason::EndsComment));
            }
            _ => {}
        }
        self.edit_content(&path, span.clone(), new_content, |old, new| {
            match (old, new) {
                (
                    NodeKind::Leaf(LeafKind::Comment { .. }),
                    NodeKind::Leaf(LeafKind::Comment { .. }),
                ) => Ok(()),
                _ => Err(Reason::Internal(
                    "EditComment must keep the Node a Comment".into(),
                )),
            }
        })
    }

    /// `EditDeclaration`: replaces a Declaration's body span, the
    /// opening/closing delimiter never touched (§Declarations — kept intact
    /// by construction, not a separate check). Refused when the Node isn't
    /// a Declaration, or the new body doesn't reparse into the same shape —
    /// no separate validity check duplicated outside that one mechanism
    /// (same precedent as `rename_tag`/`set_attribute`).
    fn edit_declaration(&mut self, id: NodeId, new_content: String) -> Result<(), Refusal> {
        let path = self.locate(id)?;
        let NodeKind::Leaf(LeafKind::Declaration { span, .. }) = &node_at(&self.nodes, &path).kind
        else {
            return Err(refusal(Reason::Internal(
                "EditDeclaration targets a Declaration".into(),
            )));
        };
        self.edit_content(&path, span.clone(), new_content, |old, new| {
            match (old, new) {
                (
                    NodeKind::Leaf(LeafKind::Declaration { kind: ok, .. }),
                    NodeKind::Leaf(LeafKind::Declaration { kind: nk, .. }),
                ) if ok == nk => Ok(()),
                _ => Err(Reason::OtherDeclaration),
            }
        })
    }

    /// `InsertNode`: splices `text` (parsed as markup) in where
    /// `placed_insert` says, and selects the first Node it made.
    /// Runs through the structural-replace mechanism (§Node identity):
    /// every other Node keeps its id, the inserted subtree gets fresh ones.
    /// Refused when the target doesn't exist, `Inside` targets a
    /// non-Element or a self-closing one, or the spliced text doesn't
    /// reparse into a clean insert at that one point (including two Text
    /// nodes merging across the edit point — see the M4 plan, "Open
    /// questions").
    fn insert_node(
        &mut self,
        target: NodeId,
        position: InsertPosition,
        text: String,
    ) -> Result<(), Refusal> {
        let target = match (position, self.targets(target)?) {
            (InsertPosition::Inside, _) => target,
            (InsertPosition::Before, (path, range)) => {
                children_at(&self.nodes, &path)[range.start].id
            }
            (InsertPosition::After, (path, range)) => {
                children_at(&self.nodes, &path)[range.end - 1].id
            }
        };
        if position == InsertPosition::Inside {
            self.check_can_hold(target)?;
        }
        if let (InsertPosition::Inside, Some(place)) = (position, self.self_closing(target)?) {
            return self.fill(place, text);
        }
        let (offset, parent_path, index, text) = self.placed_insert(target, position, text)?;
        if let Some(reason) = self.content_error(&text, parent_path.len()) {
            return Err(refusal(reason));
        }
        let first_new_id = self.next_id;
        let edit = edit::apply_structural(
            doc!(self),
            offset..offset,
            text,
            &parent_path,
            index..index,
            &mut self.next_id,
        )
        .map_err(|refused| self.cannot_stand(&parent_path, refused))?;
        let inserted = &edit.nodes[index - edit.run.range.start..];
        let selected = first_inserted(inserted, first_new_id).or(self.selected);
        self.commit(edit, selected);
        Ok(())
    }

    /// The indentation at `pos`, when only that is before it on its line and
    /// lines may move there: not where white space is content, among the
    /// children at `parent_path`.
    fn own_line(&self, parent_path: &[usize], pos: usize) -> Option<&str> {
        line_indent(&self.text, pos).filter(|_| !edit::preserves_space(&self.nodes, parent_path))
    }

    /// Why `text` cannot stand inside `depth` Elements, whatever they are.
    fn content_error(&self, text: &str, depth: usize) -> Option<Reason> {
        match self.format {
            SourceFormat::Xml => xml::content_error(text, depth),
            SourceFormat::Html => html::stray_end_tag(text).map(Reason::ClosesNothingHere),
            SourceFormat::Markdown => None,
        }
    }

    /// Why well-formed content was refused among the children of
    /// `parent_path`; `refused` says it in general.
    fn cannot_stand(&self, parent_path: &[usize], refused: Refusal) -> Refusal {
        match self.format {
            SourceFormat::Html | SourceFormat::Markdown => refused,
            SourceFormat::Xml if parent_path.is_empty() => refusal(Reason::OnlyMiscBesideRoot),
            SourceFormat::Xml => refusal(Reason::TextBesideText),
        }
    }

    /// Refuses an HTML tag that has nothing inside, as `<br>`.
    fn check_can_hold(&self, target: NodeId) -> Result<(), Refusal> {
        match &node_at(&self.nodes, &self.locate(target)?).kind {
            NodeKind::Element {
                tag, empty: true, ..
            } if self.format == SourceFormat::Html && html::is_void(&tag.to_ascii_lowercase()) => {
                Err(refusal(Reason::AlwaysEmpty(tag.clone())))
            }
            _ => Ok(()),
        }
    }

    /// Whether two **Attribute** names are one. Case counts only in XML.
    fn is_same(&self, a: &str, b: &str) -> bool {
        match self.format {
            SourceFormat::Xml => a == b,
            SourceFormat::Html => a.eq_ignore_ascii_case(b),
            SourceFormat::Markdown => a == b,
        }
    }

    fn check_tag(&self, name: &str) -> Result<(), Refusal> {
        check_name(name, |name| match self.format {
            SourceFormat::Xml => xml::is_name(name),
            SourceFormat::Html => {
                name.starts_with(|c: char| c.is_ascii_alphabetic()) && html::is_name(name)
            }
            SourceFormat::Markdown => unreachable!("`edit_markdown` does all with tags"),
        })
    }

    fn check_attribute(&self, name: &str) -> Result<(), Refusal> {
        check_name(name, |name| match self.format {
            SourceFormat::Xml => xml::is_name(name),
            SourceFormat::Html => html::is_name(name),
            SourceFormat::Markdown => unreachable!("`edit_markdown` does all with Attributes"),
        })
    }

    /// Whether one Element holds all others, so that what is inserted at it
    /// is meant for its inside. Markdown has blocks beside each other.
    pub fn has_root(&self) -> bool {
        self.format != SourceFormat::Markdown
    }

    /// What an automatic **Wrap** proposes: empty where only the user knows.
    pub fn wrap_tag(&self) -> &'static str {
        match self.format {
            SourceFormat::Xml => "",
            SourceFormat::Html => "span",
            SourceFormat::Markdown => "",
        }
    }

    /// The path of `target` when it is an Element of one tag, which has to
    /// be written as two to hold something.
    fn self_closing(&self, target: NodeId) -> Result<Option<Vec<usize>>, Refusal> {
        let path = self.locate(target)?;
        let NodeKind::Element { empty: true, .. } = node_at(&self.nodes, &path).kind else {
            return Ok(None);
        };
        Ok(Some(path))
    }

    /// `InsertNode` inside an Element without an end tag: it gets one.
    fn fill(&mut self, mut path: Vec<usize>, text: String) -> Result<(), Refusal> {
        if let Some(reason) = self.content_error(&text, path.len()) {
            return Err(refusal(reason));
        }
        let node = node_at(&self.nodes, &path);
        let NodeKind::Element { tag, .. } = &node.kind else {
            unreachable!("only an Element is self-closing");
        };
        let markup = text.starts_with('<').then(|| text.trim_end());
        let content = match (markup, self.own_line(&path, node.span.start)) {
            (Some(markup), Some(indent)) => self.on_own_lines(markup, indent, node.span.start),
            _ => text,
        };
        let open = self.text[..node.span.end - "/>".len()].trim_end().len();
        let splice = Splice {
            range: open..node.span.end,
            text: format!(">{content}</{tag}>"),
        };
        let index = path.pop().expect("path to a Node is never empty");
        let first_new_id = self.next_id;
        let edit = edit::apply_kept(
            doc!(self),
            splice,
            &path,
            index..index + 1,
            Kept::Filled,
            &mut self.next_id,
        )?;
        let filled = &edit.nodes[index - edit.run.range.start];
        let selected = first_inserted(&filled.children, first_new_id).or(self.selected);
        self.commit(edit, selected);
        Ok(())
    }

    /// `markup` between the tags of an Element that starts at `outer` and is
    /// indented by `indent`: on lines of its own, one level deeper.
    fn on_own_lines(&self, markup: &str, indent: &str, outer: usize) -> String {
        let eol = line_ending(&self.text, outer);
        let unit = indent_unit(&self.nodes, &self.text).unwrap_or("  ");
        let inner = format!("{indent}{unit}");
        let markup = fitted(markup, &inner, self.format);
        format!("{eol}{inner}{markup}{eol}{indent}")
    }

    /// Where an inserted `text` goes, as an offset, a parent path and an
    /// index, and `text` with its line break and indentation. Markup next
    /// to a Node that starts its own line gets a line of its own, indented
    /// the same (story 47), and never comes between that Node and its
    /// **Extent**. Plain text, and markup inside a line, go in as given.
    fn placed_insert(
        &self,
        target: NodeId,
        position: InsertPosition,
        text: String,
    ) -> Result<(usize, Vec<usize>, usize, String), Refusal> {
        let path = self.locate(target)?;
        let node = node_at(&self.nodes, &path);
        let (offset, parent_path, old_range) = insert_position(node, path, position)?;
        let index = old_range.start;
        let siblings = children_at(&self.nodes, &parent_path);
        let markup = text.starts_with('<').then(|| text.trim_end());
        let eol = line_ending(&self.text, node.span.start);

        // The Node to line up with, and the one to come after.
        let (beside, last) = match position {
            InsertPosition::Before => {
                let start = edit::widen_for_leading_comments(siblings, &self.text, index);
                let text = match (markup, self.own_line(&parent_path, offset)) {
                    (Some(markup), Some(indent)) => {
                        format!("{}{eol}{indent}", fitted(markup, indent, self.format))
                    }
                    _ => text,
                };
                return Ok((siblings[start].span.start, parent_path, start, text));
            }
            InsertPosition::After => {
                let target = index - 1;
                // A comment on the same line stays with the target, also
                // with a space between them.
                let last = edit::trailing_comment_of(siblings, target, &self.text);
                (target, last.unwrap_or(target))
            }
            InsertPosition::Inside => {
                let Some(last) = siblings
                    .iter()
                    .rposition(|n| !edit::is_hidden_whitespace(n))
                else {
                    let (Some(markup), Some(indent)) =
                        (markup, self.own_line(&parent_path, node.span.start))
                    else {
                        return Ok((offset, parent_path, index, text));
                    };
                    let mut text = self.on_own_lines(markup, indent, node.span.start);
                    let Some(whitespace) = siblings.first() else {
                        return Ok((offset, parent_path, 0, text));
                    };
                    // The white space there leads to the end tag.
                    text.truncate(text.len() - eol.len() - indent.len());
                    return Ok((whitespace.span.start, parent_path, 0, text));
                };
                let beside = (0..=last)
                    .rev()
                    .find(|&i| line_indent(&self.text, siblings[i].span.start).is_some())
                    .unwrap_or(last);
                (beside, last)
            }
        };
        let end = siblings[last].span.end;
        let text = match (
            markup,
            self.own_line(&parent_path, siblings[beside].span.start),
        ) {
            (Some(markup), Some(indent)) if ends_line(&self.text, end) => {
                format!("{eol}{indent}{}", fitted(markup, indent, self.format))
            }
            _ => text,
        };
        Ok((end, parent_path, last + 1, text))
    }

    /// `DeleteNode`: removes the target's whole span plus its **Extent**'s
    /// three cheap pieces — a stack of **leading comments** directly above
    /// (each attached to the next by an ordinary one-line separator, no
    /// blank line between, §Extent's **leading comments**, M10), its own
    /// **Trailing comment** when it has one (M18), and, right after that (a
    /// swallowed Trailing comment, or the target itself when it has none),
    /// a hidden-whitespace sibling's own blank-line run (§Extent's
    /// **Trailing blank lines**, M9). Takes whole lines when nothing else is
    /// on them (`whole_lines`, M22). Refused when the target doesn't exist, or is a document's
    /// only root Element (an XML document always needs exactly one).
    fn delete_node(&mut self, target: NodeId) -> Result<(), Refusal> {
        let (parent_path, range) = self.targets(target)?;
        self.check_root_stays(&parent_path, range.clone(), Reason::DeleteRoot)?;

        let Extent { gone, span, .. } = self.extent(&parent_path, range);
        let edit = edit::apply_structural(
            doc!(self),
            self.removable(&parent_path, span),
            String::new(),
            &parent_path,
            gone.clone(),
            &mut self.next_id,
        )?;
        let selected = self.selection_after_removal(&edit, gone);
        self.commit(edit, selected);
        Ok(())
    }

    /// Refuses with `reason` when no root Element would be left outside
    /// `range`.
    fn check_root_stays(
        &self,
        parent_path: &[usize],
        range: Range<usize>,
        reason: Reason,
    ) -> Result<(), Refusal> {
        let is_element = |node: &&Node| matches!(node.kind, NodeKind::Element { .. });
        let taken = |nodes: &[Node]| nodes.iter().filter(is_element).count();
        if parent_path.is_empty() {
            let gone = taken(&self.nodes[range]);
            if gone > 0 && gone == taken(&self.nodes) {
                return Err(refusal(reason));
            }
        }
        Ok(())
    }

    /// What goes with the children in `range` when they are taken out.
    fn extent(&self, parent_path: &[usize], range: Range<usize>) -> Extent {
        let siblings = children_at(&self.nodes, parent_path);
        let (index, last) = (range.start, range.end - 1);
        let trails = edit::is_trailing_comment(siblings, index, &self.text);
        let leading_start = if trails && edit::is_blank(&siblings[index - 1]) {
            // A Trailing comment takes the blank before it instead.
            index - 1
        } else {
            edit::widen_for_leading_comments(siblings, &self.text, index)
        };
        let (end, after) =
            edit::widen_for_trailing_comment(siblings, &self.text, last, siblings[last].span.end);
        // The blank lines after a Trailing comment belong to its owner.
        let span_end = match trails {
            true => end,
            false => edit::widen_for_trailing_blank(siblings, &self.text, after - 1, end).0,
        };
        let start = siblings[leading_start].span.start;
        Extent {
            gone: leading_start..after,
            text: if trails {
                siblings[index].span.start
            } else {
                start
            }..end,
            span: start..span_end,
        }
    }

    /// What to take out along with `span`, among the children at
    /// `parent_path`: its whole lines, unless white space is content there.
    fn removable(&self, parent_path: &[usize], span: Range<usize>) -> Range<usize> {
        match edit::preserves_space(&self.nodes, parent_path) {
            true => span,
            false => whole_lines(&self.text, span),
        }
    }

    /// `Wrap`: puts a new Element around the target. Markup on lines of its
    /// own moves one level deeper, between the lines of the two tags; text,
    /// and anything inside a line, is wrapped in place.
    fn wrap(&mut self, target: NodeId, tag: String) -> Result<(), Refusal> {
        let (parent_path, old_range) = self.targets(target)?;
        self.check_tag(&tag)?;
        let index = old_range.start;
        let targets = &children_at(&self.nodes, &parent_path)[old_range.clone()];
        let span = targets[0].span.start..targets[targets.len() - 1].span.end;

        let is_text = |node: &Node| matches!(node.kind, NodeKind::Leaf(LeafKind::Text { .. }));
        let indent = self
            .own_line(&parent_path, span.start)
            .filter(|_| ends_line(&self.text, span.end))
            .filter(|_| !targets.iter().all(is_text) && self.text.trim_end().contains('\n'));
        let content = match indent {
            Some(indent) => {
                let eol = line_ending(&self.text, span.start);
                let unit = indent_unit(&self.nodes, &self.text).unwrap_or("  ");
                let inner = format!("{indent}{unit}");
                let moved = {
                    let doc = Doc {
                        nodes: targets,
                        ..doc!(self)
                    };
                    edit::moved_lines(doc, span.clone(), (indent, &inner))
                };
                format!("{eol}{inner}{moved}{eol}{indent}")
            }
            None => self.text[span.clone()].to_string(),
        };

        let first_new_id = self.next_id;
        let edit = edit::apply_kept(
            doc!(self),
            Splice {
                range: span,
                text: format!("<{tag}>{content}</{tag}>"),
            },
            &parent_path,
            old_range,
            Kept::Wrapped,
            &mut self.next_id,
        )?;
        let wrapper = first_new(&edit, index, first_new_id);
        self.commit(edit, wrapper);
        Ok(())
    }

    /// `Unwrap`: puts an Element's children in its place, each with its id.
    /// The lines that held only its tags go, and the children move out one
    /// level; an empty Element goes with its line. Refused for a Leaf node,
    /// which has nothing to unwrap, and at the top level, as `DeleteNode`
    /// is for the root Element.
    fn unwrap(&mut self, target: NodeId) -> Result<(), Refusal> {
        let mut parent_path = self.locate(target)?;
        let node = node_at(&self.nodes, &parent_path);
        if !matches!(node.kind, NodeKind::Element { .. }) {
            return Err(refusal(Reason::UnwrapLeaf));
        }
        let index = parent_path.pop().expect("path to a Node is never empty");
        if parent_path.is_empty() {
            return Err(refusal(Reason::UnwrapRoot));
        }
        let path = [parent_path.as_slice(), &[index]].concat();
        let indent = self
            .own_line(&parent_path, node.span.start)
            .filter(|_| !edit::preserves_space(&self.nodes, &path));

        let (open, close) = edit::tag_spans(node);
        let inner = open.end..close.start.max(open.end);
        // The content without the white space beside the tags, and its line's.
        let is_space = |c| matches!(c, ' ' | '\t' | '\r' | '\n');
        let content = &self.text[inner.clone()];
        let start = inner.end - content.trim_start_matches(is_space).len();
        let end = inner.start + content.trim_end_matches(is_space).len();
        let edit = match indent {
            _ if inner.is_empty() => None,
            Some(_) if start == inner.end && ends_line(&self.text, node.span.end) => None,
            Some(indent) if start < end && self.text[inner.start..start].contains('\n') => {
                let from = line_indent(&self.text, start).unwrap_or_default();
                let to_end = match self.text[end..inner.end].contains('\n') {
                    true => end,
                    false => inner.end,
                };
                let range = start..to_end;
                let doc = Doc {
                    nodes: &node.children,
                    ..doc!(self)
                };
                Some(edit::moved_lines(doc, range, (from, indent)))
            }
            _ => Some(content.to_string()),
        };
        let gone = index..index + 1;
        let edit = match edit {
            Some(content) => edit::apply_kept(
                doc!(self),
                Splice {
                    range: node.span.clone(),
                    text: content,
                },
                &parent_path,
                gone.clone(),
                Kept::Unwrapped,
                &mut self.next_id,
            )?,
            None => edit::apply_structural(
                doc!(self),
                self.removable(&parent_path, node.span.clone()),
                String::new(),
                &parent_path,
                gone.clone(),
                &mut self.next_id,
            )?,
        };
        let children = &children_at(&self.nodes, &parent_path)[index].children;
        let selected = (0..children.len())
            .filter(|&i| self.has_row(children, i))
            .map(|i| children[i].id)
            .find(|&id| find(&edit.nodes, id).is_some())
            .or_else(|| self.selection_after_removal(&edit, gone));
        self.commit(edit, selected);
        Ok(())
    }

    /// `Format` of the siblings `range`, or of the whole document, with what
    /// is around its Nodes.
    fn format(
        &mut self,
        parent_path: Vec<usize>,
        range: Range<usize>,
        document: bool,
    ) -> Result<(), Refusal> {
        if !self.has_tree() {
            return Err(refusal(Reason::NoTree));
        }
        let targets = &children_at(&self.nodes, &parent_path)[range.clone()];
        let span = match document {
            true => 0..self.text.len(),
            false => targets[0].span.start..targets[targets.len() - 1].span.end,
        };
        let own = format::common_unit(&self.text, &self.nodes);
        let style = Style {
            unit: &self.format_style.unit(own),
            eol: line_ending(&self.text, span.start),
        };
        let text = if document {
            let text = format::document(&self.text, targets, self.format, style);
            match self.format_style.eol() {
                Some(eol) => format::with_line_ends(&text, eol),
                None => text,
            }
        } else {
            format::part(doc!(self), &parent_path, range.clone(), style)
        };
        if text == self.text[span.clone()] {
            return Err(refusal(Reason::NothingToFormat));
        }
        let splice = Splice { range: span, text };
        let next_id = &mut self.next_id;
        let edit = edit::apply_spaced(doc!(self), splice, &parent_path, range, next_id)?;
        // Not `commit`: no Node is new to the **Filter**.
        let part = Part::make(&mut self.text, &mut self.nodes, &self.search, edit);
        let selected = self.selected;
        self.finish(vec![part], true, selected);
        // A space that was selected can have lost its row.
        let both_have_rows = self.several().is_some_and(|(path, range)| {
            let siblings = children_at(&self.nodes, path);
            self.has_row(siblings, range.start) && self.has_row(siblings, range.end - 1)
        });
        if self.selected != selected || !both_have_rows {
            self.anchor = None;
        }
        Ok(())
    }

    /// `Remark`: puts `<!--` and `-->` around the source text of the
    /// targets. The new Comment gets a fresh id; those of the Nodes are not
    /// used again (§Node identity). Refused when the targets are not side by
    /// side, or are a document's only root Element, or hold a comment.
    fn remark(&mut self, targets: Vec<NodeId>) -> Result<(), Refusal> {
        let (parent_path, range) = match targets[..] {
            [target] => self.targets(target)?,
            _ => self.adjacent(targets)?,
        };
        self.check_root_stays(&parent_path, range.clone(), Reason::RemarkRoot)?;

        let nodes = &children_at(&self.nodes, &parent_path)[range.clone()];
        let span = nodes[0].span.start..nodes[nodes.len() - 1].span.end;
        let inner = &self.text[span.clone()];
        match self.format {
            SourceFormat::Xml if inner.contains("--") => {
                return Err(refusal(Reason::RemarkComment));
            }
            SourceFormat::Html if !html::is_comment(&format!("<!--{inner}-->")) => {
                return Err(refusal(Reason::EndsComment));
            }
            _ => {}
        }

        let first_new_id = self.next_id;
        let edit = edit::apply_structural(
            doc!(self),
            span,
            format!("<!--{inner}-->"),
            &parent_path,
            range.clone(),
            &mut self.next_id,
        )?;
        let comment = first_new(&edit, range.start, first_new_id);
        self.commit(edit, comment);
        Ok(())
    }

    /// The path of the parent of `targets` and which of its children they
    /// are. Refused when there are none, or when they are not side by side
    /// in one parent; hidden whitespace between them needs no naming, as it
    /// has no row (M16).
    fn adjacent(&self, targets: Vec<NodeId>) -> Result<(Vec<usize>, Range<usize>), Refusal> {
        let refused = |why: &str| refusal(Reason::Internal(why.into()));
        let apart = || refused("Remark targets must be adjacent siblings");
        let mut parent_path: Option<Vec<usize>> = None;
        let mut named = std::collections::BTreeSet::new();
        for id in targets {
            let mut path = self.locate(id)?;
            named.insert(path.pop().expect("path to a Node is never empty"));
            if *parent_path.get_or_insert_with(|| path.clone()) != path {
                return Err(apart());
            }
        }
        let (Some(parent_path), Some(&first), Some(&last)) =
            (parent_path, named.first(), named.last())
        else {
            return Err(refused("Remark needs at least one target"));
        };
        let siblings = children_at(&self.nodes, &parent_path);
        if !(first..=last).all(|i| named.contains(&i) || edit::is_hidden_whitespace(&siblings[i])) {
            return Err(apart());
        }
        Ok((parent_path, first..last + 1))
    }

    /// `Unremark`: replaces the target Comment's whole span with its own
    /// body text, unchanged — the same "splice existing text back in and
    /// reparse" trick `Unwrap` uses. Runs through the structural-replace
    /// mechanism: the target's own index is replaced by however many Nodes
    /// the body parses into, each getting a fresh id (§Node identity, M6);
    /// the removed Comment's own id is never reused. Refused when the
    /// target doesn't exist, isn't a Comment, or the body doesn't reparse
    /// cleanly at that one point.
    fn unremark(&mut self, target: NodeId) -> Result<(), Refusal> {
        let mut parent_path = self.locate(target)?;
        let node = node_at(&self.nodes, &parent_path);
        let NodeKind::Leaf(LeafKind::Comment { span: content, .. }) = &node.kind else {
            return Err(refusal(Reason::Internal(
                "Unremark targets a Comment".into(),
            )));
        };
        let (span, content_span) = (node.span.clone(), content.clone());
        let inner = self.text[content_span].to_string();
        let markup = inner.contains('<');
        let index = parent_path.pop().expect("path to a Node is never empty");
        if let Some(reason) = self.content_error(&inner, parent_path.len()) {
            return Err(refusal(reason));
        }

        let first_new_id = self.next_id;
        let edit = edit::apply_structural(
            doc!(self),
            span,
            inner,
            &parent_path,
            index..index + 1,
            &mut self.next_id,
        )
        .map_err(|refused| match markup {
            true => self.cannot_stand(&parent_path, refused),
            false => refusal(Reason::NoMarkup),
        })?;
        let selected = first_new(&edit, index, first_new_id)
            .or_else(|| self.selection_after_removal(&edit, index..index + 1));
        self.commit(edit, selected);
        Ok(())
    }

    /// `Move`: swaps the target Node with its nearest sibling in
    /// `direction` that is not hidden whitespace (W7), splicing both
    /// Nodes' own original source text swapped while leaving anything
    /// skipped between them untouched. Runs through the structural-replace
    /// mechanism: both Nodes (and their subtrees') keep their ids
    /// (§Node identity, M7). M14 widens the swap's larger-index endpoint
    /// (`hi`, regardless of whether that is `target` or its swap partner)
    /// forward for its own Trailing blank lines too, via the same
    /// `widen_for_trailing_blank` helper `delete_node`/`move_to` already
    /// use — `hi`'s own run travels with it instead of being stranded with
    /// `lo` after the swap. M15 gives this its own leading-comment
    /// Extent-awareness too, which needs two separate fixes rather than
    /// one, since this direction runs opposite M14's: (a) the partner
    /// search itself can land directly on a Node that is really someone
    /// else's leading comment, so `Up` searches past `target`'s own
    /// leading-comment chain first (`widen_for_leading_comments`) instead
    /// of starting right at `target`, and `Down` resolves whatever it
    /// finds forward to that Node's real, terminal owner
    /// (`widen_for_following_comments`) rather than taking it as-is; (b)
    /// once the partner is correctly chosen, both `lo` and `hi` bring
    /// their own leading-comment chain along — `lo`'s own chain widens the
    /// splice's start backward (the same mechanism `delete_node`/`move_to`
    /// already use), `hi`'s own chain is peeled off the preserved middle's
    /// own tail by a new shape, `move_leading_comments_shape` (see the M15
    /// plan). M20 gives this the trailing-side mirror: (a) `Down`'s own
    /// forward search can land directly on `target`'s own Trailing
    /// comment, so it now starts past it instead
    /// (`widen_for_trailing_comment`), and `Up`'s own backward search can
    /// land on a comment that is really a different Node's own Trailing
    /// comment, so whatever it finds is resolved to that comment's real
    /// owner (`widen_for_preceding_comment`) rather than taken as-is; (b)
    /// both `lo` and `hi` bring their own single Trailing comment along
    /// too — `hi`'s own is swallowed by the same outer widening chain
    /// M18/M19 already use (ahead of its own Trailing-blank widening),
    /// `lo`'s own is already inside the splice range and simply reordered
    /// in the replacement text; a new shape, `move_trailing_comments_shape`
    /// (forward mirror of M15's `move_leading_comments_shape`), peels it
    /// off the preserved middle's own head (see the M20 plan). Refused
    /// when the target doesn't exist, or has no such neighbor in that
    /// direction (already the first/last visible sibling).
    fn mv(&mut self, target: NodeId, direction: MoveDirection) -> Result<(), Refusal> {
        let mut parent_path = self.locate(target)?;
        let index = parent_path.pop().expect("path to a Node is never empty");
        let siblings = children_at(&self.nodes, &parent_path);

        let partner_index = match direction {
            MoveDirection::Up => {
                let target_leading_start =
                    edit::widen_for_leading_comments(siblings, &self.text, index);
                (0..target_leading_start)
                    .rev()
                    .find(|&i| !edit::is_line_space(&siblings[i]))
                    .map(|i| edit::widen_for_preceding_comment(siblings, &self.text, i))
            }
            MoveDirection::Down => {
                let (_, target_trail_start) = edit::widen_for_trailing_comment(
                    siblings,
                    &self.text,
                    index,
                    siblings[index].span.end,
                );
                (target_trail_start..siblings.len())
                    .find(|&i| !edit::is_line_space(&siblings[i]))
                    .map(|i| edit::widen_for_following_comments(siblings, &self.text, i))
            }
        }
        .ok_or_else(|| {
            refusal(match direction {
                MoveDirection::Up => Reason::AlreadyFirst,
                MoveDirection::Down => Reason::AlreadyLast,
            })
        })?;

        let lo = index.min(partner_index);
        let hi = index.max(partner_index);
        let lo_leading_start = edit::widen_for_leading_comments(siblings, &self.text, lo);
        let mut hi_leading_start = edit::widen_for_leading_comments(siblings, &self.text, hi);
        // `lo` may itself be one of `hi`'s leading comments: only those
        // below it go along with `hi`.
        while hi_leading_start <= lo {
            hi_leading_start += 2;
        }
        let (lo_trail_end, lo_after_comment_index) =
            edit::widen_for_trailing_comment(siblings, &self.text, lo, siblings[lo].span.end);
        let (hi_comment_end, hi_after_comment_index) =
            edit::widen_for_trailing_comment(siblings, &self.text, hi, siblings[hi].span.end);
        let (hi_widened_end, hi_old_range_end) = edit::widen_for_trailing_blank(
            siblings,
            &self.text,
            hi_after_comment_index - 1,
            hi_comment_end,
        );
        let start = siblings[lo_leading_start].span.start;
        let end = hi_widened_end;
        let hi_own_comments_text =
            self.text[siblings[hi_leading_start].span.start..siblings[hi].span.start].to_string();
        let b_text = self.text[siblings[hi].span.clone()].to_string();
        let hi_own_trailing_text = self.text[siblings[hi].span.end..hi_comment_end].to_string();
        let hi_trail_text = if hi_old_range_end == hi_after_comment_index + 1 {
            self.text[siblings[hi_after_comment_index].span.start..hi_widened_end].to_string()
        } else {
            String::new()
        };
        let true_middle_text =
            self.text[lo_trail_end..siblings[hi_leading_start].span.start].to_string();
        let lo_own_comments_text =
            self.text[siblings[lo_leading_start].span.start..siblings[lo].span.start].to_string();
        let a_text = self.text[siblings[lo].span.clone()].to_string();
        let lo_own_trailing_text = self.text[siblings[lo].span.end..lo_trail_end].to_string();
        let replacement = format!(
            "{hi_own_comments_text}{b_text}{hi_own_trailing_text}{hi_trail_text}{true_middle_text}{lo_own_comments_text}{a_text}{lo_own_trailing_text}"
        );

        let mut edit = edit::apply_structural(
            doc!(self),
            start..end,
            replacement,
            &parent_path,
            lo_leading_start..hi_old_range_end,
            &mut self.next_id,
        )?;
        // Not every mix of comments on the two sides has a `splice` shape of
        // its own, and without one the Nodes would come back with new ids.
        // Both groups' places are known here: one first, one last.
        let hi_group = &siblings[hi_leading_start..hi_after_comment_index];
        let lo_group = &siblings[lo_leading_start..lo_after_comment_index];
        let hi_start = lo_leading_start - edit.run.range.start;
        let after = edit.run.range.end - hi_after_comment_index;
        let lo_start = (edit.nodes.len().checked_sub(after + lo_group.len()))
            .filter(|&lo_start| hi_start + hi_group.len() <= lo_start)
            .ok_or_else(|| doc!(self).others_changed())?;
        edit::carry_moved_ids(&mut edit.nodes, hi_start, hi_group)
            .and_then(|()| edit::carry_moved_ids(&mut edit.nodes, lo_start, lo_group))
            .map_err(|_| doc!(self).others_changed())?;
        // Among equal comments `splice` can also mistake the hidden whitespace
        // between the groups, which stays where it is.
        let between = &siblings[lo_after_comment_index..hi_leading_start];
        let new = &mut edit.nodes[hi_start + hi_group.len()..lo_start];
        for (node, old) in new.iter_mut().zip(between) {
            node.id = old.id;
        }
        self.commit(edit, self.selected);
        Ok(())
    }

    /// `MoveTo`: repositions `moved` before, after, or inside `target` —
    /// anywhere in the tree, not just a same-parent swap (§Move, copy, and
    /// paste, story 53, M11). Two sequential internal edits instead of a
    /// new dual-parent `splice` shape: `delete_node`'s own removal
    /// mechanism (Node-only, no Extent — `Move`'s own Extent-awareness is
    /// not yet covered, see the M11 plan's "Not in M11"), then
    /// `insert_position`/`apply_structural` again for the placement,
    /// re-locating `target` by id against the post-removal tree first (so
    /// a same-parent move to a non-adjacent position falls out of this for
    /// free, with no index bookkeeping by hand). `insert_position`'s own
    /// default path gives the newly spliced-in subtree(s) fresh ids, same
    /// as a plain `InsertNode`; `edit::carry_moved_ids` swaps those for
    /// the carried Node(s)' own old ones (§Node identity) at the known
    /// destination position. The second edit is worked out on the document
    /// the first one leaves; when it is refused, the first is taken back.
    ///
    /// M12 grows the removal step with a best-effort carry of `moved`'s
    /// own **Trailing blank lines**; M13 grows it again with `moved`'s own
    /// leading comments, always carried (no collision check needed — see
    /// the M13 plan's "Why always carried"), each keeping its own id via
    /// the same `carry_moved_ids` call, now generalized to a Node range.
    ///
    /// Refused when `moved` or `target` doesn't exist, when they are the
    /// same Node, when `target` is `moved` itself or one of its own
    /// descendants (would move a Node into itself), when `moved` is a
    /// document's only root Element (same guard `delete_node` has), or
    /// when `Inside` targets a Leaf node or a self-closing Element (same
    /// guard `insert_position`/`InsertNode` has).
    fn move_to(
        &mut self,
        moved: NodeId,
        target: NodeId,
        position: InsertPosition,
    ) -> Result<(), Refusal> {
        if moved == target {
            return Err(refusal(Reason::MoveToItself));
        }
        let moved_path = self.locate(moved)?;
        let target_path_before = self.locate(target)?;
        let moved_node = node_at(&self.nodes, &moved_path);
        let moved_span = moved_node.span.clone();
        if target_path_before.starts_with(moved_path.as_slice()) {
            return Err(refusal(Reason::MoveIntoItself));
        }
        // Spaces there would parse, but are no Node that could keep the ID.
        let beside_root = target_path_before.len() == 1 && position != InsertPosition::Inside;
        let is_blank = matches!(&moved_node.kind,
            NodeKind::Leaf(LeafKind::Text { content, cdata: false, .. }) if content.trim().is_empty());
        if beside_root && is_blank {
            return Err(refusal(Reason::TextBesideRoot));
        }

        if position == InsertPosition::Inside {
            self.check_can_hold(target)?;
        }

        let mut src_parent_path = moved_path;
        let src_index = src_parent_path
            .pop()
            .expect("path to a Node is never empty");
        let is_element = matches!(moved_node.kind, NodeKind::Element { .. });
        if src_parent_path.is_empty() && is_element {
            let root_elements = self
                .nodes
                .iter()
                .filter(|n| matches!(n.kind, NodeKind::Element { .. }))
                .count();
            if root_elements <= 1 {
                return Err(refusal(Reason::MoveRoot));
            }
        }

        let siblings = children_at(&self.nodes, &src_parent_path);
        let leading_start = edit::widen_for_leading_comments(siblings, &self.text, src_index);

        // M19: sweep forward over the moved Node's own Trailing comment,
        // if any, before M12's own Trailing-blank-lines sweep below — so
        // that sweep, when it runs, starts from the swallowed comment's
        // own index instead (mirrors M18's `delete_node` composition).
        let (comment_end, after_comment_index) =
            edit::widen_for_trailing_comment(siblings, &self.text, src_index, moved_span.end);
        let (widened_end, _) = edit::widen_for_trailing_blank(
            siblings,
            &self.text,
            after_comment_index - 1,
            comment_end,
        );
        let splice_start = siblings[leading_start].span.start;

        // Leading comments (§Extent's leading comments, M13) and the
        // moved Node's own Trailing comment (M19): always carried — a
        // Comment's own markup delimiter can't merge with adjacent Text,
        // so (unlike the Trailing blank-line run below) no collision is
        // possible and no drop path is needed. `carried_old` therefore
        // reaches `after_comment_index`, one slot past the moved Node
        // when a Trailing comment was swallowed above.
        let carried_old: Vec<Node> = siblings[leading_start..after_comment_index].to_vec();
        let moved_text = self.text[splice_start..comment_end].to_string();
        let blank_lines = self.text[comment_end..widened_end].to_string();

        let gone = leading_start..after_comment_index;
        let removal = edit::apply_structural(
            doc!(self),
            splice_start..widened_end,
            String::new(),
            &src_parent_path,
            gone.clone(),
            &mut self.next_id,
        )?;
        let selected = self
            .selected
            .filter(|&id| find(&carried_old, id).is_some())
            .or_else(|| self.selection_after_removal(&removal, gone));

        if self.filter().is_some() {
            self.search.kept.insert(moved);
        }
        let text_before = self.text.clone();
        let removed = Part::make(&mut self.text, &mut self.nodes, &self.search, removal);
        let placement =
            match self.place_moved(target, position, moved_text, &blank_lines, &carried_old) {
                Ok(placement) => placement,
                Err(refusal) => {
                    removed.undo(&mut self.text, &mut self.nodes, &self.search, self.format);
                    self.check();
                    return Err(refusal);
                }
            };
        let placed = Part::make(&mut self.text, &mut self.nodes, &self.search, placement);

        // Moved to where it was is no step, unless ids changed places.
        let mut changed = true;
        if self.text == text_before {
            let ids = edit::document_order_ids(&self.nodes);
            placed.undo(&mut self.text, &mut self.nodes, &self.search, self.format);
            removed.undo(&mut self.text, &mut self.nodes, &self.search, self.format);
            changed = edit::document_order_ids(&self.nodes) != ids;
            removed.redo(&mut self.text, &mut self.nodes, &self.search, self.format);
            placed.redo(&mut self.text, &mut self.nodes, &self.search, self.format);
        }
        self.finish(vec![removed, placed], changed, selected);
        Ok(())
    }

    /// The second half of `MoveTo`: puts what the first took out before,
    /// after or inside `target`.
    fn place_moved(
        &mut self,
        target: NodeId,
        position: InsertPosition,
        moved_text: String,
        blank_lines: &str,
        carried_old: &[Node],
    ) -> Result<Edit, Refusal> {
        let target_path = edit::locate(&self.nodes, target).ok_or_else(|| {
            refusal(Reason::Internal(
                "the move target was lost by removing the moved Node".into(),
            ))
        })?;
        let target_node = node_at(&self.nodes, &target_path);
        let (offset, dest_parent_path, dest_old_range) =
            insert_position(target_node, target_path, position)?;
        let dest_index = dest_old_range.start;

        // Best-effort Extent carry (§Extent's Trailing blank lines, M12):
        // a run was swallowed from the source above; reproduce it right
        // after the moved Node (and its own Trailing comment, M19) at
        // the destination too, unless that would collide with hidden
        // whitespace already sitting there (the common `After` case
        // where the target isn't the last child) — a collision is
        // dropped, not refused, same convention M7/M11 use for their own
        // hidden-whitespace edge cases.
        let dest_siblings = children_at(&self.nodes, &dest_parent_path);
        let collides = matches!(
            dest_siblings.get(dest_old_range.end),
            Some(ws) if edit::is_hidden_whitespace(ws)
        );
        let blank_lines = if collides { "" } else { blank_lines };

        let mut edit = edit::apply_structural(
            doc!(self),
            offset..offset,
            format!("{moved_text}{blank_lines}"),
            &dest_parent_path,
            dest_old_range,
            &mut self.next_id,
        )?;
        let start = dest_index - edit.run.range.start;
        edit::carry_moved_ids(&mut edit.nodes, start, carried_old)
            .map_err(|_| doc!(self).others_changed())?;
        Ok(edit)
    }

    /// Windowed View rows, the total row count, and the selection (§The
    /// Session seam); a strict subset of the spec's full Snapshot, see
    /// `crate::snapshot`.
    pub fn snapshot(&self, range: Range<usize>) -> Snapshot {
        let mut kept = self.rows.borrow_mut();
        let all: &[view::Row] = match self.raw.is_some() || self.repair.is_some() {
            true => &[],
            false => {
                let list = || view::rows(&self.nodes, &self.view());
                let rows = kept.get_or_insert_with(list);
                debug_assert!(*rows == list(), "the rows changed, but were kept");
                rows
            }
        };
        let total_rows = all.len();
        let start = range.start.min(total_rows);
        let end = range.end.min(total_rows).max(start);
        let path = self.selected.and_then(|id| self.locate(id).ok());
        let rows = all[start..end]
            .iter()
            .map(|row| {
                let closed = row.fold == Some(Fold::Collapsed);
                let node = view::node_of(&self.nodes, all, row);
                let preview = match closed && self.format == SourceFormat::Markdown {
                    true => crate::syntax::markdown::preview(node),
                    false => String::new(),
                };
                let row = ViewRow::new(row, node);
                ViewRow {
                    preview,
                    matches: self.search.places(&row.text),
                    problem: self.lint.severity(row.id, closed),
                    ..row
                }
            })
            .collect();
        Snapshot {
            rows,
            total_rows,
            selection: self.selection(all, path.as_deref()),
            can_undo: self.history.can_undo() || self.raw.as_ref().is_some_and(Buffer::can_undo),
            can_redo: self.history.can_redo() && self.check_applied().is_ok()
                || self.raw.as_ref().is_some_and(Buffer::can_redo),
            unsaved: self.history.unsaved() || self.check_applied().is_err(),
            search: self.search_state(path.as_deref()),
            comments_hidden: self.search.comments_hidden,
            problems: Problems {
                // Nothing else is done until the **Repair** is answered.
                check_due: self.lint.due && self.repair.is_none(),
                ..self.lint.state(self.selected)
            },
            resource_request: self
                .schema
                .request()
                .filter(|_| self.repair.is_none())
                .map(String::from),
            repair: (self.repair.as_ref())
                .map(|repair| repair.pane(range.clone(), !self.has_tree())),
            raw: (self.repair.is_none())
                .then(|| self.raw_pane(range))
                .flatten(),
        }
    }

    fn raw_pane(&self, range: Range<usize>) -> Option<RawPane> {
        let buffer = self.raw.as_ref()?;
        let total_lines = buffer.total_lines();
        let end = range.end.min(total_lines);
        Some(RawPane {
            lines: (range.start..end)
                .filter_map(|line| self.raw_line(line))
                .collect(),
            total_lines,
            caret: buffer.caret(),
            caret_line: buffer.line_at(buffer.caret()),
            len: buffer.text(&self.text).len(),
            changed: buffer.is_changed(),
            whitespace_shown: self.whitespace_shown,
            has_tree: self.has_tree(),
        })
    }

    /// One line of the **Raw pane**, for the caret to move to. `None` when
    /// there is none, or the tree is shown.
    pub fn raw_line(&self, line: usize) -> Option<RawLine> {
        let buffer = self.raw.as_ref()?;
        let place = buffer.line(&self.text, line)?;
        let selected = (self.check_applied().ok())
            .and_then(|()| self.locate(self.selected?).ok())
            .is_some_and(|path| {
                let span = &node_at(&self.nodes, &path).span;
                place.start < span.end.max(span.start + 1) && span.start <= place.end
            });
        Some(RawLine {
            start: place.start,
            text: buffer.text(&self.text)[place.clone()].to_string(),
            selected,
            error: buffer.error_in(&place).cloned(),
        })
    }

    /// A part of the text the **Raw pane** shows, to copy it.
    pub fn raw_text(&self, range: Range<usize>) -> Option<&str> {
        self.raw.as_ref()?.text(&self.text).get(range)
    }

    /// `selected` is the path of the selected Node.
    fn search_state(&self, selected: Option<&[usize]>) -> Option<SearchState> {
        (self.search.is_on() || self.filter.is_some()).then(|| SearchState {
            text: self.search.text().to_string(),
            filter: self.filter.is_some(),
            total: search::total(&self.nodes),
            current: selected
                .filter(|path| node_at(&self.nodes, path).found.matches())
                .map(|path| search::before(&self.nodes, path)),
        })
    }

    /// `None` when nothing is selected, or the selected Node is gone.
    fn selection(&self, rows: &[view::Row], path: Option<&[usize]>) -> Option<Selection> {
        let id = self.selected?;
        let path = path?;
        let mut breadcrumb = Vec::with_capacity(path.len());
        for (depth, &index) in path.iter().enumerate() {
            let node = &children_at(&self.nodes, &path[..depth])[index];
            let label = match &node.kind {
                NodeKind::Element { tag, .. } => tag.as_str(),
                NodeKind::Leaf(LeafKind::Text { .. }) => "text",
                NodeKind::Leaf(LeafKind::Comment { .. }) => "comment",
                NodeKind::Leaf(LeafKind::Declaration { .. }) => "declaration",
            };
            breadcrumb.push(Crumb {
                id: node.id,
                label: label.to_string(),
            });
        }
        let (&index, parent_path) = path.split_last()?;
        let siblings = children_at(&self.nodes, parent_path);
        let body = match &siblings[index].kind {
            NodeKind::Element {
                tag, attributes, ..
            } => DetailBody::Element {
                tag: tag.clone(),
                attributes: attributes.clone(),
            },
            NodeKind::Leaf(LeafKind::Text { content, cdata, .. }) => DetailBody::Text {
                content: content.clone(),
                cdata: *cdata,
            },
            NodeKind::Leaf(LeafKind::Comment { content, .. }) => DetailBody::Comment {
                content: content.clone(),
            },
            NodeKind::Leaf(LeafKind::Declaration {
                kind,
                content,
                span,
            }) => DetailBody::Declaration {
                kind: *kind,
                body: match kind {
                    // Its lines can have the marks of a quote before them.
                    DeclarationKind::LinkDefinition => content.clone(),
                    _ => self.text[span.clone()].to_string(),
                },
            },
        };
        Some(Selection {
            id,
            row: rows.iter().position(|row| row.id == id),
            several: self.several_rows(rows),
            breadcrumb,
            detail: Detail {
                body,
                trailing_comment: self.trailing_comment_at(siblings, index),
            },
        })
    }

    /// For the Snapshot: how many Nodes are selected, and their rows.
    fn several_rows(&self, rows: &[view::Row]) -> Option<Several> {
        let (parent_path, range) = self.several()?;
        let siblings = children_at(&self.nodes, parent_path);
        let (first, last) = (siblings[range.start].id, siblings[range.end - 1].id);
        let start = rows.iter().position(|row| row.id == first)?;
        let last = start + rows[start..].iter().position(|row| row.id == last)?;
        let inside = rows[last + 1..].iter();
        let inside = inside.take_while(|row| row.depth > rows[last].depth);
        Some(Several {
            count: range.filter(|&i| self.has_row(siblings, i)).count(),
            rows: start..last + 1 + inside.count(),
        })
    }

    /// The live text, reflecting every committed edit (§Lossless round
    /// trip: unedited bytes are never touched).
    pub fn serialize(&self) -> String {
        self.text.clone()
    }

    /// What to write to the file: `serialize`, after the byte order mark if
    /// there was one.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.text.len() + BOM.len_utf8());
        if self.bom {
            bytes.extend_from_slice(BOM.encode_utf8(&mut [0; 4]).as_bytes());
        }
        bytes.extend_from_slice(self.text.as_bytes());
        bytes
    }

    /// Whether the document ends its lines in CRLF, as its first one does, so
    /// that a host's new lines can too.
    pub fn uses_crlf(&self) -> bool {
        line_ending(&self.text, 0) == "\r\n"
    }

    /// The style **Format** writes in from now on.
    pub fn set_format_style(&mut self, style: FormatStyle) {
        self.format_style = style;
    }

    /// Whether `name` can be a new **Attribute** of `element`: a valid name
    /// that is not there yet. `SetAttribute` would change an existing one.
    pub fn check_new_attribute(&self, element: NodeId, name: &str) -> Result<(), Refusal> {
        if self.format == SourceFormat::Markdown {
            return self.check_new_markdown_attribute(element, name);
        }
        let (_, attributes, ..) = self.attributes_of(element, "SetAttribute")?;
        self.check_attribute(name)?;
        if attributes.iter().any(|(n, _)| self.is_same(n, name)) {
            return Err(refusal(Reason::AttributeHere(name.to_string())));
        }
        Ok(())
    }

    /// `Copy` (M8): the target Node's own source text — not its Extent
    /// (§Extent: copy acts on the Node alone, same as Remark and Wrap, even
    /// after M9/M10 gave `delete_node` Trailing-blank-lines and
    /// leading-comments awareness).
    /// Read-only: never mutates the document; the host is responsible for
    /// the clipboard itself. Not an Intent — `dispatch`'s
    /// `Result<(), Refusal>` has nowhere to carry the returned text.
    pub fn copy(&self, target: NodeId) -> Result<String, Refusal> {
        let (parent_path, range) = self.targets(target)?;
        if self.format == SourceFormat::Markdown {
            return Ok(self.markdown_fragment(&parent_path, range));
        }
        let targets = &children_at(&self.nodes, &parent_path)[range];
        let span = targets[0].span.start..targets[targets.len() - 1].span.end;
        Ok(self.text[span].to_string())
    }

    /// `Cut`: `DeleteNode`, and what it took out: the Node with its leading
    /// comments and its **Trailing comment**, but not the blank lines after
    /// them. Refused as `DeleteNode` is.
    pub fn cut(&mut self, target: NodeId) -> Result<String, Refusal> {
        if self.repair.is_some() {
            return Err(refusal(Reason::AcceptOrDeclineFirst));
        }
        self.check_applied()?;
        let (parent_path, range) = self.targets(target)?;
        let text = match self.format {
            SourceFormat::Markdown => self.markdown_fragment(&parent_path, range),
            _ => self.text[self.extent(&parent_path, range).text].to_string(),
        };
        self.dispatch(Intent::DeleteNode(target))?;
        self.anchor = None;
        Ok(text)
    }

    /// `target`'s own **Trailing comment** (§Extent, story 29), if it has
    /// one: a Comment sitting on the same source line right after it,
    /// which `view.rs` already excludes from its own row (M17) — this is
    /// the query surface a host's Detail panel needs to show it. Read-only,
    /// like `copy`: not an Intent, nowhere to carry returned text through
    /// `dispatch`. `None` for a nonexistent id as well as a target with no
    /// Trailing comment: this is a query, not a mutation, so there is
    /// nothing to refuse.
    pub fn trailing_comment(&self, target: NodeId) -> Option<String> {
        let path = edit::locate(&self.nodes, target)?;
        let (&index, parent_path) = path.split_last()?;
        self.trailing_comment_at(children_at(&self.nodes, parent_path), index)
            .map(|comment| comment.content)
    }

    fn trailing_comment_at(&self, siblings: &[Node], index: usize) -> Option<TrailingComment> {
        if let Some(next) = edit::trailing_comment_of(siblings, index, &self.text) {
            if let NodeKind::Leaf(LeafKind::Comment { content, .. }) = &siblings[next].kind {
                return Some(TrailingComment {
                    id: siblings[next].id,
                    content: content.clone(),
                });
            }
        }
        None
    }
}

fn no_repair() -> Refusal {
    refusal(Reason::NoRepair)
}

fn no_raw_pane() -> Refusal {
    refusal(Reason::NoRawPane)
}

fn refusal(reason: Reason) -> Refusal {
    Refusal { reason }
}

/// What is between the `<!DOCTYPE` and its `>`.
fn doctype<'a>(nodes: &[Node], text: &'a str) -> Option<&'a str> {
    nodes.iter().find_map(|node| match &node.kind {
        NodeKind::Leaf(LeafKind::Declaration { content, span, .. })
            if content.starts_with("<!DOCTYPE") =>
        {
            Some(&text[span.clone()])
        }
        _ => None,
    })
}

fn check_name(name: &str, is_name: impl Fn(&str) -> bool) -> Result<(), Refusal> {
    if name.is_empty() {
        return Err(refusal(Reason::EmptyName));
    }
    if !is_name(name) {
        return Err(refusal(Reason::BadName(name.to_string())));
    }
    Ok(())
}

/// What goes with a Node when it is taken out (§Extent).
struct Extent {
    /// The siblings that go.
    gone: Range<usize>,
    /// The Node and its comments.
    text: Range<usize>,
    /// The same with the blank lines after them.
    span: Range<usize>,
}

/// What `Session::attributes_of` returns.
type OpenTagAttributes = (
    Vec<usize>,
    Vec<(String, String)>,
    Vec<AttributeSpans>,
    usize,
);

/// Where `InsertNode`'s text (or `MoveTo`'s moved Node) lands relative to
/// `node`, as an offset plus the structural-replace mechanism's own
/// `parent_path`/`old_range` (extracted from `InsertNode`'s own logic,
/// M4, so `MoveTo`'s own placement step, M11, reuses it exactly). `path`
/// is `node`'s own full path (as `edit::locate` returns it); `Before`/
/// `After` land at `node`'s own whole span, `Inside` just before its
/// close tag, always as the last child. Refused when `Inside` targets a
/// non-Element or a self-closing one (no close tag to land before).
fn insert_position(
    node: &Node,
    path: Vec<usize>,
    position: InsertPosition,
) -> Result<(usize, Vec<usize>, Range<usize>), Refusal> {
    match position {
        InsertPosition::Before => {
            let mut parent_path = path;
            let index = parent_path.pop().expect("path to a Node is never empty");
            Ok((node.span.start, parent_path, index..index))
        }
        InsertPosition::After => {
            let mut parent_path = path;
            let index = parent_path.pop().expect("path to a Node is never empty");
            Ok((node.span.end, parent_path, (index + 1)..(index + 1)))
        }
        InsertPosition::Inside => {
            let close_name_span = match &node.kind {
                NodeKind::Element {
                    close_tag_name_span: Some(span),
                    ..
                } => span.clone(),
                NodeKind::Element {
                    tag, empty: true, ..
                } => {
                    return Err(refusal(Reason::NothingInside(tag.clone())));
                }
                // HTML lets its end tag out.
                NodeKind::Element { .. } => {
                    let len = node.children.len();
                    return Ok((node.span.end, path, len..len));
                }
                _ => return Err(refusal(Reason::InsideLeaf)),
            };
            // The close tag's Name is always immediately preceded by `</`
            // (XML's ETag grammar allows no whitespace there), so its
            // start is exactly two bytes before the Name span.
            let close_tag_start = close_name_span.start - 2;
            let len = node.children.len();
            Ok((close_tag_start, path, len..len))
        }
    }
}

/// The first Node, from the sibling at `index` on, that `edit` makes.
fn first_new(edit: &Edit, index: usize, first_new_id: u32) -> Option<NodeId> {
    first_row_since(&edit.nodes[index - edit.run.range.start..], first_new_id)
}

/// The first inserted one of `nodes`; not its leading comments, so that what
/// was cut with them is selected as before.
fn first_inserted(nodes: &[Node], first_new_id: u32) -> Option<NodeId> {
    let first = first_row_since(nodes, first_new_id)?;
    let at = nodes.iter().position(|node| node.id == first)?;
    let owner = nodes.get(at + edit::leading_group_len(&nodes[at..]))?;
    Some(owner.id)
        .filter(|id| id.is_since(first_new_id))
        .or(Some(first))
}

/// The first of `nodes` that is new since `first_new_id` and gives a row.
fn first_row_since(nodes: &[Node], first_new_id: u32) -> Option<NodeId> {
    nodes
        .iter()
        .find(|n| n.id.is_since(first_new_id) && !edit::is_hidden_whitespace(n))
        .map(|n| n.id)
}

/// `markup` with its lines after the first moved, for a first line that is
/// indented by `indent`. What it was indented by before shows at the first
/// other line of the same depth.
fn fitted(markup: &str, indent: &str, format: SourceFormat) -> String {
    let nodes = match markup.contains('\n') {
        true => edit::parse_content(markup, format).unwrap_or_default(),
        false => Vec::new(),
    };
    let from = nodes.iter().enumerate().find_map(|(i, node)| {
        let is_element = matches!(node.kind, NodeKind::Element { .. });
        let starts = [
            (i > 0).then_some(node.span.start),
            is_element.then(|| edit::tag_spans(node).1.start),
        ];
        let on_a_later_line = |start: &usize| markup[..*start].contains('\n');
        (starts.into_iter().flatten())
            .filter(on_a_later_line)
            .find_map(|start| line_indent(markup, start))
    });
    match from {
        Some(from) => {
            let doc = Doc {
                text: markup,
                nodes: &nodes,
                format,
            };
            edit::moved_lines(doc, 0..markup.len(), (from, indent))
        }
        None => markup.to_string(),
    }
}

/// The spaces and tabs between the start of `pos`'s line and `pos`, or
/// `None` when the line has anything else there.
fn line_indent(text: &str, pos: usize) -> Option<&str> {
    let before = &text[..pos];
    let indent = &before[before.rfind('\n').map_or(0, |newline| newline + 1)..];
    indent
        .bytes()
        .all(|b| b == b' ' || b == b'\t')
        .then_some(indent)
}

/// Whether nothing but spaces and tabs follows `pos` on its line.
fn ends_line(text: &str, pos: usize) -> bool {
    let rest = text[pos..].trim_start_matches([' ', '\t']);
    rest.is_empty() || rest.starts_with(['\n', '\r'])
}

/// The line ending used just before `pos`, or else after it.
fn line_ending(text: &str, pos: usize) -> &'static str {
    let newline = text[..pos]
        .rfind('\n')
        .or_else(|| text[pos..].find('\n').map(|i| pos + i));
    match newline {
        Some(i) if text[..i].ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

/// One level of indentation: how much deeper the first indented child in
/// the document is than its parent.
fn indent_unit<'a>(nodes: &[Node], text: &'a str) -> Option<&'a str> {
    nodes.iter().find_map(|node| {
        let outer = line_indent(text, node.span.start);
        node.children
            .iter()
            .filter(|child| !edit::is_hidden_whitespace(child))
            .find_map(|child| {
                line_indent(text, child.span.start)?
                    .strip_prefix(outer?)
                    .filter(|unit| !unit.is_empty())
            })
            .or_else(|| indent_unit(&node.children, text))
    })
}

/// Grows `span` to its whole lines when nothing else is on them, so that a
/// delete leaves no line of spaces behind: with the line break after them,
/// so that the line before keeps its own, or else, at the end of the file,
/// with the one before. On the document's first line, the lines after go
/// too, up to the next one with content.
fn whole_lines(text: &str, span: Range<usize>) -> Range<usize> {
    let Some(indent) = line_indent(text, span.start) else {
        return span;
    };
    if !ends_line(text, span.end) {
        return span;
    }
    let line_start = span.start - indent.len();
    let rest = &text[span.end..];
    match text[..line_start].strip_suffix('\n') {
        Some(before) => {
            let after = rest.trim_start_matches([' ', '\t']);
            let own = after
                .strip_prefix("\r\n")
                .or_else(|| after.strip_prefix('\n'));
            match own {
                Some(next) => line_start..text.len() - next.len(),
                None => {
                    let start = before.strip_suffix('\r').unwrap_or(before).len();
                    start..text.len() - after.len()
                }
            }
        }
        None => {
            let blank = rest.len() - rest.trim_start().len();
            let end = rest[..blank].rfind('\n').map_or(blank, |i| i + 1);
            0..span.end + end
        }
    }
}

fn find(nodes: &[Node], id: NodeId) -> Option<&Node> {
    for node in nodes {
        if node.id == id {
            return Some(node);
        }
        if let Some(found) = find(&node.children, id) {
            return Some(found);
        }
    }
    None
}
