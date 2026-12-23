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
//! layout — see `docs/plan/2026-12-23-tagy-core-m22-plan.md`. A file
//! that does not parse, or whose extension isn't recognized, is still a
//! hard load error — Repair and real Dialect detection are later work (see
//! `docs/plan/2026-12-07-tagy-core-m1-plan.md`, "Not in M1").

use crate::edit::{self, Refusal};
use crate::history::{History, State};
use crate::snapshot::{Crumb, Detail, DetailBody, Selection, Snapshot, TrailingComment};
use crate::syntax::xml;
use crate::tree::node::{LeafKind, Node, NodeId, NodeKind};
use crate::tree::project::{self, AttributeSpans};
use crate::tree::view::{self, CollapseState};
use std::ops::Range;

/// Why `Session::load` refused a file.
#[derive(Debug, Clone)]
pub enum LoadError {
    /// `file_name`'s extension isn't recognized (M1: only `.xml`).
    UnrecognizedExtension,
    /// The file is not well-formed XML.
    NotWellFormed { pos: usize, message: String },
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
#[derive(Debug, Clone)]
pub enum Intent {
    SelectNode(NodeId),
    ToggleCollapse(NodeId),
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
    /// guard `InsertNode` has).
    MoveTo(NodeId, NodeId, InsertPosition),
    /// Takes the last edit back: text, Node ids and selection. Refused when
    /// there is nothing to undo.
    Undo,
    /// Makes the last undone edit again. Refused when there is nothing to
    /// redo.
    Redo,
}

/// Where `InsertNode` places its new text relative to the target Node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertPosition {
    Before,
    After,
    /// Appends as the target Element's last child.
    Inside,
}

/// Which neighbouring sibling `Move` swaps the target with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    nodes: Vec<Node>,
    collapse: CollapseState,
    selected: Option<NodeId>,
    /// Next never-yet-used Node id (§Node identity): seeded from
    /// `project`'s Node count at `load`, only ever incremented — by the
    /// structural-replace mechanism (`InsertNode`/`DeleteNode`/`Wrap`/
    /// `Unwrap`) — never reused, even across a Node's own deletion.
    next_id: u32,
    history: History,
}

impl Session {
    pub fn load(text: &str, file_name: &str) -> Result<Self, LoadError> {
        if !file_name.ends_with(".xml") {
            return Err(LoadError::UnrecognizedExtension);
        }
        let result = xml::parse(text);
        if let Some(err) = result.error {
            return Err(LoadError::NotWellFormed {
                pos: err.pos,
                message: err.message,
            });
        }
        let root = xml::syntax_node(result.green);
        let (nodes, next_id) = project::project(&root);
        Ok(Self {
            text: text.to_string(),
            nodes,
            collapse: CollapseState::default(),
            selected: None,
            next_id,
            history: History::new(),
        })
    }

    pub fn dispatch(&mut self, intent: Intent) -> Result<(), Refusal> {
        match intent {
            Intent::SelectNode(id) => {
                self.selected = Some(id);
                Ok(())
            }
            Intent::ToggleCollapse(id) => {
                if let Some(node) = find(&self.nodes, id) {
                    let default = view::default_collapsed(node);
                    self.collapse.toggle(id, default);
                    // The selection never disappears into a collapsed Element.
                    let hides_selection = self.collapse.is_collapsed(id, default)
                        && self
                            .selected
                            .is_some_and(|selected| find(&node.children, selected).is_some());
                    if hides_selection {
                        self.selected = Some(id);
                    }
                }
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
            Intent::Move(id, direction) => self.mv(id, direction),
            Intent::MoveTo(id, target, position) => self.move_to(id, target, position),
            Intent::Undo => {
                let selected = self
                    .history
                    .undo(&mut self.text, &mut self.nodes)
                    .ok_or_else(|| refusal("nothing to undo"))?;
                self.check();
                self.select_visible(selected);
                Ok(())
            }
            Intent::Redo => {
                let selected = self
                    .history
                    .redo(&mut self.text, &mut self.nodes)
                    .ok_or_else(|| refusal("nothing to redo"))?;
                self.check();
                self.select_visible(selected);
                Ok(())
            }
        }
    }

    /// Tells the Session that the host has written `serialize`'s text to
    /// disk: `Snapshot::unsaved` is false until the next edit, and again
    /// whenever undo or redo leads back here.
    pub fn mark_saved(&mut self) {
        self.history.mark_saved();
    }

    /// Every edit ends here: stores its result as one undo step and selects
    /// `selected`, or the nearest Node that has a View row.
    fn commit(&mut self, text: String, nodes: Vec<Node>, selected: Option<NodeId>) {
        let selected = selected.and_then(|id| visible(&nodes, &text, id));
        self.history.record(
            State {
                text: &self.text,
                nodes: &self.nodes,
                selected: self.selected,
            },
            State {
                text: &text,
                nodes: &nodes,
                selected,
            },
        );
        self.text = text;
        self.nodes = nodes;
        self.check();
        self.select_visible(selected);
    }

    /// After every change, in debug builds only: it takes as long as a load.
    fn check(&self) {
        debug_assert!(
            edit::matches_text(&self.nodes, &self.text),
            "the tree is not what the text parses to"
        );
    }

    /// Selects `id` and opens every collapsed Element around it.
    fn select_visible(&mut self, id: Option<NodeId>) {
        self.selected = id;
        let Some(path) = id.and_then(|id| edit::locate(&self.nodes, id)) else {
            return;
        };
        for depth in 1..path.len() {
            let (&index, parent_path) = path[..depth].split_last().expect("depth starts at 1");
            let ancestor = &children_at(&self.nodes, parent_path)[index];
            let default = view::default_collapsed(ancestor);
            if self.collapse.is_collapsed(ancestor.id, default) {
                self.collapse.toggle(ancestor.id, default);
            }
        }
    }

    /// What to select once `siblings[gone]` have left `nodes`: the
    /// selection itself if it is still there, else the next sibling with a
    /// View row, else the previous one, else the parent.
    fn selection_after_removal(
        &self,
        parent_path: &[usize],
        gone: Range<usize>,
        nodes: &[Node],
    ) -> Option<NodeId> {
        let selected = self.selected?;
        if find(nodes, selected).is_some() {
            return Some(selected);
        }
        let siblings = children_at(&self.nodes, parent_path);
        (gone.end..siblings.len())
            .chain((0..gone.start).rev())
            .filter(|&i| view::has_row(siblings, i, &self.text))
            .map(|i| siblings[i].id)
            .find(|&id| find(nodes, id).is_some())
            .or_else(|| {
                let (&index, grandparent_path) = parent_path.split_last()?;
                Some(children_at(&self.nodes, grandparent_path)[index].id)
            })
    }

    /// `EditText`: replaces a Text node's (CDATA included) content span.
    /// Refused when the Node isn't a Text node, when new CDATA content would
    /// contain `]]>` (§CDATA — checked up front, since that's always wrong),
    /// or when the result doesn't reparse into the same tree shape.
    fn edit_text(&mut self, id: NodeId, new_content: String) -> Result<(), Refusal> {
        let (span, is_cdata) = match find(&self.nodes, id) {
            Some(Node {
                kind: NodeKind::Leaf(LeafKind::Text { cdata, span, .. }),
                ..
            }) => (span.clone(), *cdata),
            Some(_) => {
                return Err(refusal("EditText targets a Text node"));
            }
            None => return Err(refusal("no such Node")),
        };
        if is_cdata && new_content.contains("]]>") {
            return Err(refusal("a CDATA section's content cannot contain ']]>'"));
        }
        if !is_cdata && new_content.contains('<') {
            return Err(refusal("write < as &lt;"));
        }
        if !is_cdata && new_content.is_empty() {
            return Err(refusal("text cannot be empty; delete it instead"));
        }
        let old_nodes = self.nodes.clone();
        let (new_text, new_nodes) =
            edit::apply(&self.text, &old_nodes, vec![(span, new_content)], |nodes| {
                edit::assert_same_shape_except(&old_nodes, nodes, id, &|old_kind, new_kind| match (
                    old_kind, new_kind,
                ) {
                    (
                        NodeKind::Leaf(LeafKind::Text { cdata: oc, .. }),
                        NodeKind::Leaf(LeafKind::Text { cdata: nc, .. }),
                    ) if oc == nc => Ok(()),
                    _ => Err(
                        "EditText must keep the Node a Text node with the same CDATA-ness"
                            .to_string(),
                    ),
                })
            })?;
        self.commit(new_text, new_nodes, self.selected);
        Ok(())
    }

    /// `RenameTag`: replaces an Element's open (and, unless self-closing,
    /// close) tag Name span. Refused when the Node isn't an Element, or the
    /// new name doesn't reparse into a valid tag — no separate Name-validity
    /// check duplicated outside that one reparse-and-compare mechanism.
    fn rename_tag(&mut self, id: NodeId, new_tag: String) -> Result<(), Refusal> {
        let (open_span, close_span) = match find(&self.nodes, id) {
            Some(Node {
                kind:
                    NodeKind::Element {
                        open_tag_name_span,
                        close_tag_name_span,
                        ..
                    },
                ..
            }) => (open_tag_name_span.clone(), close_tag_name_span.clone()),
            Some(_) => return Err(refusal("RenameTag targets an Element")),
            None => return Err(refusal("no such Node")),
        };
        check_name(&new_tag)?;
        let mut replacements = vec![(open_span, new_tag.clone())];
        if let Some(close_span) = close_span {
            replacements.push((close_span, new_tag.clone()));
        }
        let old_nodes = self.nodes.clone();
        let (new_text, new_nodes) = edit::apply(&self.text, &old_nodes, replacements, |nodes| {
            edit::assert_same_shape_except(&old_nodes, nodes, id, &|old_kind, new_kind| match (
                old_kind, new_kind,
            ) {
                (
                    NodeKind::Element { attributes: oa, .. },
                    NodeKind::Element {
                        tag: nt,
                        attributes: na,
                        ..
                    },
                ) if oa == na && nt == &new_tag => Ok(()),
                _ => Err(
                    "RenameTag must keep the Node an Element with the same Attributes".to_string(),
                ),
            })
        })?;
        self.commit(new_text, new_nodes, self.selected);
        Ok(())
    }

    /// `SetAttribute`: adds the Attribute when absent, edits its value when
    /// present. A value keeps its quote character unless it contains it;
    /// one with both kinds is refused. A new Attribute goes last, after the
    /// same whitespace as the one before it.
    fn set_attribute(&mut self, id: NodeId, name: String, value: String) -> Result<(), Refusal> {
        let (mut attributes, spans, name_end) = self.attributes_of(id, "SetAttribute")?;
        check_name(&name)?;
        let index = attributes.iter().position(|(n, _)| *n == name);
        let quote = match index {
            Some(i) if self.text[spans[i].value.clone()].starts_with('\'') => '\'',
            _ => '"',
        };
        let quote = match (value.contains('"'), value.contains('\'')) {
            (true, true) => return Err(refusal(
                "an Attribute value cannot contain both ' and \", write one as &apos; or &quot;",
            )),
            (true, false) => '\'',
            (false, true) => '"',
            (false, false) => quote,
        };
        let quoted = format!("{quote}{value}{quote}");
        let replacement = match index {
            Some(i) => {
                attributes[i].1 = value;
                (spans[i].value.clone(), quoted)
            }
            None => {
                let end = spans.last().map_or(name_end, |last| last.value.end);
                let space = spans.last().map_or(" ", |last| {
                    let before = &self.text[..last.name.start];
                    &before[before.trim_end().len()..]
                });
                let added = format!("{space}{name}={quoted}");
                attributes.push((name, value));
                (end..end, added)
            }
        };
        self.edit_open_tag(id, replacement, attributes, "SetAttribute")
    }

    /// `RemoveAttribute`: drops the Attribute and the whitespace before it
    /// (a no-op, not a Refusal, if it is already absent).
    fn remove_attribute(&mut self, id: NodeId, name: String) -> Result<(), Refusal> {
        let (mut attributes, spans, _) = self.attributes_of(id, "RemoveAttribute")?;
        let Some(index) = attributes.iter().position(|(n, _)| *n == name) else {
            return Ok(());
        };
        attributes.remove(index);
        let start = self.text[..spans[index].name.start].trim_end().len();
        let removed = start..spans[index].value.end;
        self.edit_open_tag(id, (removed, String::new()), attributes, "RemoveAttribute")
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
        let (mut attributes, spans, _) = self.attributes_of(id, "RenameAttribute")?;
        let Some(index) = attributes.iter().position(|(n, _)| *n == old_name) else {
            return Err(refusal(format!("no such Attribute '{old_name}'")));
        };
        check_name(&new_name)?;
        if old_name != new_name && attributes.iter().any(|(n, _)| *n == new_name) {
            return Err(refusal(format!(
                "Attribute '{new_name}' already exists on this Element"
            )));
        }
        attributes[index].0 = new_name.clone();
        self.edit_open_tag(
            id,
            (spans[index].name.clone(), new_name),
            attributes,
            "RenameAttribute",
        )
    }

    /// An Element's Attributes, where each one is in the text, and where
    /// its open tag's Name ends — or a Refusal naming `intent_name`.
    fn attributes_of(
        &self,
        id: NodeId,
        intent_name: &'static str,
    ) -> Result<OpenTagAttributes, Refusal> {
        match find(&self.nodes, id) {
            Some(Node {
                kind:
                    NodeKind::Element {
                        attributes,
                        open_tag_span,
                        open_tag_name_span,
                        ..
                    },
                ..
            }) => Ok((
                attributes.clone(),
                project::attribute_spans(&self.text, open_tag_span.clone()),
                open_tag_name_span.end,
            )),
            Some(_) => Err(refusal(format!("{intent_name} targets an Element"))),
            None => Err(refusal("no such Node")),
        }
    }

    /// Shared by the three Attribute Intents: makes the one replacement and
    /// confirms the target Element kept its tag and ended up with exactly
    /// `attributes`.
    fn edit_open_tag(
        &mut self,
        id: NodeId,
        replacement: (Range<usize>, String),
        attributes: Vec<(String, String)>,
        intent_name: &'static str,
    ) -> Result<(), Refusal> {
        let (new_text, new_nodes) =
            edit::apply(&self.text, &self.nodes, vec![replacement], |nodes| {
                edit::assert_same_shape_except(
                    &self.nodes,
                    nodes,
                    id,
                    &|old_kind, new_kind| match (old_kind, new_kind) {
                        (
                            NodeKind::Element { tag: ot, .. },
                            NodeKind::Element {
                                tag: nt,
                                attributes: na,
                                ..
                            },
                        ) if ot == nt && na == &attributes => Ok(()),
                        _ => Err(format!(
                            "{intent_name} must keep the Node an Element with the same tag"
                        )),
                    },
                )
            })?;
        self.commit(new_text, new_nodes, self.selected);
        Ok(())
    }

    /// `EditComment`: replaces a Comment's text span. Refused when the Node
    /// isn't a Comment, or when the new text would contain `--` (§Comments
    /// and Remark — checked up front, since that's always wrong inside an
    /// XML comment, the same shape `edit_text` uses for CDATA's `]]>`).
    fn edit_comment(&mut self, id: NodeId, new_content: String) -> Result<(), Refusal> {
        let span = match find(&self.nodes, id) {
            Some(Node {
                kind: NodeKind::Leaf(LeafKind::Comment { span, .. }),
                ..
            }) => span.clone(),
            Some(_) => return Err(refusal("EditComment targets a Comment")),
            None => return Err(refusal("no such Node")),
        };
        if new_content.contains("--") || new_content.ends_with('-') {
            return Err(refusal("a comment cannot contain -- or end in -"));
        }
        let old_nodes = self.nodes.clone();
        let (new_text, new_nodes) =
            edit::apply(&self.text, &old_nodes, vec![(span, new_content)], |nodes| {
                edit::assert_same_shape_except(&old_nodes, nodes, id, &|old_kind, new_kind| match (
                    old_kind, new_kind,
                ) {
                    (
                        NodeKind::Leaf(LeafKind::Comment { .. }),
                        NodeKind::Leaf(LeafKind::Comment { .. }),
                    ) => Ok(()),
                    _ => Err("EditComment must keep the Node a Comment".to_string()),
                })
            })?;
        self.commit(new_text, new_nodes, self.selected);
        Ok(())
    }

    /// `EditDeclaration`: replaces a Declaration's body span, the
    /// opening/closing delimiter never touched (§Declarations — kept intact
    /// by construction, not a separate check). Refused when the Node isn't
    /// a Declaration, or the new body doesn't reparse into the same shape —
    /// no separate validity check duplicated outside that one mechanism
    /// (same precedent as `rename_tag`/`set_attribute`).
    fn edit_declaration(&mut self, id: NodeId, new_content: String) -> Result<(), Refusal> {
        let span = match find(&self.nodes, id) {
            Some(Node {
                kind: NodeKind::Leaf(LeafKind::Declaration { span, .. }),
                ..
            }) => span.clone(),
            Some(_) => return Err(refusal("EditDeclaration targets a Declaration")),
            None => return Err(refusal("no such Node")),
        };
        let old_nodes = self.nodes.clone();
        let (new_text, new_nodes) =
            edit::apply(&self.text, &old_nodes, vec![(span, new_content)], |nodes| {
                edit::assert_same_shape_except(&old_nodes, nodes, id, &|old_kind, new_kind| match (
                    old_kind, new_kind,
                ) {
                    (
                        NodeKind::Leaf(LeafKind::Declaration { kind: ok, .. }),
                        NodeKind::Leaf(LeafKind::Declaration { kind: nk, .. }),
                    ) if ok == nk => Ok(()),
                    _ => Err(
                        "EditDeclaration must keep the Node a Declaration of the same kind"
                            .to_string(),
                    ),
                })
            })?;
        self.commit(new_text, new_nodes, self.selected);
        Ok(())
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
        let (offset, parent_path, index, text) = self.placed_insert(target, position, text)?;
        if let Some(message) = xml::content_error(&text) {
            return Err(refusal(message));
        }
        let first_new_id = self.next_id;
        let (new_text, new_nodes) = edit::apply_structural(
            &self.text,
            offset..offset,
            text,
            &self.nodes,
            &parent_path,
            index..index,
            &mut self.next_id,
        )
        .map_err(|_| cannot_stand(&parent_path))?;
        let selected = first_new(&new_nodes, &parent_path, index, first_new_id).or(self.selected);
        self.commit(new_text, new_nodes, selected);
        Ok(())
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
        let node = find(&self.nodes, target).ok_or_else(|| refusal("no such Node"))?;
        let path = edit::locate(&self.nodes, target).expect("target just found by find");
        let (offset, parent_path, old_range) = insert_position(node, path, position)?;
        let index = old_range.start;
        let siblings = children_at(&self.nodes, &parent_path);
        let markup = text.starts_with('<').then(|| text.trim_end());
        let eol = line_ending(&self.text, node.span.start);

        // The Node to line up with, and the one to come after.
        let (beside, last) = match position {
            InsertPosition::Before => {
                let start = edit::widen_for_leading_comments(siblings, &self.text, index);
                let text = match (markup, line_indent(&self.text, offset)) {
                    (Some(markup), Some(indent)) => format!("{markup}{eol}{indent}"),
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
                        (markup, line_indent(&self.text, node.span.start))
                    else {
                        return Ok((offset, parent_path, index, text));
                    };
                    let unit = indent_unit(&self.nodes, &self.text).unwrap_or("  ");
                    let mut text = format!("{eol}{indent}{unit}{markup}");
                    let Some(whitespace) = siblings.first() else {
                        text.push_str(eol);
                        text.push_str(indent);
                        return Ok((offset, parent_path, 0, text));
                    };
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
        let text = match (markup, line_indent(&self.text, siblings[beside].span.start)) {
            (Some(markup), Some(indent)) if ends_line(&self.text, end) => {
                format!("{eol}{indent}{markup}")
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
        let node = find(&self.nodes, target).ok_or_else(|| refusal("no such Node"))?;
        let span = node.span.clone();
        let is_element = matches!(node.kind, NodeKind::Element { .. });

        let mut parent_path = edit::locate(&self.nodes, target).expect("target just found by find");
        let index = parent_path.pop().expect("path to a Node is never empty");

        if parent_path.is_empty() && is_element {
            let root_elements = self
                .nodes
                .iter()
                .filter(|n| matches!(n.kind, NodeKind::Element { .. }))
                .count();
            if root_elements <= 1 {
                return Err(refusal("cannot delete the document's only root Element"));
            }
        }

        let siblings = children_at(&self.nodes, &parent_path);
        let trails = edit::is_trailing_comment(siblings, index, &self.text);

        // M10: sweep backward through any leading comments stacked
        // directly above the target (M13: shared with `move_to`'s own
        // removal step via `widen_for_leading_comments`).
        // A Trailing comment takes the blank before it instead.
        let leading_start = if trails && edit::is_blank(&siblings[index - 1]) {
            index - 1
        } else {
            edit::widen_for_leading_comments(siblings, &self.text, index)
        };

        // M18: sweep forward over the target's own Trailing comment, if
        // any, before M9's own Trailing-blank-lines sweep below — so that
        // sweep, when it runs, starts from the swallowed comment's own
        // index instead (M9: shared with `move_to`'s own removal step via
        // `widen_for_trailing_blank`).
        let (comment_end, after_comment_index) =
            edit::widen_for_trailing_comment(siblings, &self.text, index, span.end);
        // The blank lines after a Trailing comment belong to its owner.
        let extent_end = if trails {
            comment_end
        } else {
            edit::widen_for_trailing_blank(
                siblings,
                &self.text,
                after_comment_index - 1,
                comment_end,
            )
            .0
        };
        let gone = leading_start..after_comment_index;

        let (new_text, new_nodes) = edit::apply_structural(
            &self.text,
            whole_lines(&self.text, siblings[leading_start].span.start..extent_end),
            String::new(),
            &self.nodes,
            &parent_path,
            gone.clone(),
            &mut self.next_id,
        )?;
        let selected = self.selection_after_removal(&parent_path, gone, &new_nodes);
        self.commit(new_text, new_nodes, selected);
        Ok(())
    }

    /// `Wrap`: replaces the target's own whole span with `<tag>` + the
    /// target's own original source text + `</tag>`. Runs through the
    /// structural-replace mechanism (§Node identity, M5): the wrapped Node
    /// keeps its id, the new wrapper Element gets a fresh one. Refused when
    /// the target doesn't exist, or the result doesn't reparse into a clean
    /// wrap at that one point (an invalid tag Name is caught by the
    /// reparse and refused generically, the same convention `RenameTag`
    /// already uses).
    fn wrap(&mut self, target: NodeId, tag: String) -> Result<(), Refusal> {
        let node = find(&self.nodes, target).ok_or_else(|| refusal("no such Node"))?;
        let span = node.span.clone();
        let inner = self.text[span.clone()].to_string();
        check_name(&tag)?;

        let mut parent_path = edit::locate(&self.nodes, target).expect("target just found by find");
        let index = parent_path.pop().expect("path to a Node is never empty");

        let first_new_id = self.next_id;
        let (new_text, new_nodes) = edit::apply_structural(
            &self.text,
            span,
            format!("<{tag}>{inner}</{tag}>"),
            &self.nodes,
            &parent_path,
            index..index + 1,
            &mut self.next_id,
        )?;
        let wrapper = first_new(&new_nodes, &parent_path, index, first_new_id);
        self.commit(new_text, new_nodes, wrapper);
        Ok(())
    }

    /// `Unwrap`: replaces the target Element's whole span with the
    /// concatenation of its children's own source text, in order (empty
    /// when it has none — the Element simply disappears). Runs through the
    /// structural-replace mechanism: each child keeps its id, the removed
    /// Element's own id is never reused (M5). Refused when the target
    /// doesn't exist, isn't an Element (a Leaf node has nothing to
    /// unwrap), or sits at the top level (would leave the document without
    /// exactly one root Element — the same blanket rule `DeleteNode`
    /// applies to the sole root Element).
    fn unwrap(&mut self, target: NodeId) -> Result<(), Refusal> {
        let node = find(&self.nodes, target).ok_or_else(|| refusal("no such Node"))?;
        if !matches!(node.kind, NodeKind::Element { .. }) {
            return Err(refusal("only an Element can be unwrapped"));
        }
        let span = node.span.clone();
        let inner: String = node
            .children
            .iter()
            .map(|c| self.text[c.span.clone()].to_string())
            .collect();

        let mut parent_path = edit::locate(&self.nodes, target).expect("target just found by find");
        let index = parent_path.pop().expect("path to a Node is never empty");
        if parent_path.is_empty() {
            return Err(refusal(
                "cannot unwrap a top-level Node, the document needs exactly one root Element",
            ));
        }

        let (new_text, new_nodes) = edit::apply_structural(
            &self.text,
            span,
            inner,
            &self.nodes,
            &parent_path,
            index..index + 1,
            &mut self.next_id,
        )?;
        let children = &children_at(&self.nodes, &parent_path)[index].children;
        let selected = (0..children.len())
            .filter(|&i| view::has_row(children, i, &self.text))
            .map(|i| children[i].id)
            .find(|&id| find(&new_nodes, id).is_some())
            .or_else(|| self.selection_after_removal(&parent_path, index..index + 1, &new_nodes));
        self.commit(new_text, new_nodes, selected);
        Ok(())
    }

    /// `Remark`: replaces the span from the first (lowest-index) target to
    /// the last (highest-index) target with `<!--` + that slice's own
    /// source text + `-->`. Runs through the structural-replace mechanism:
    /// the new Comment gets a fresh id; the replaced Node(s)' own ids are
    /// not reused (§Node identity, M6). Refused when `targets` is empty,
    /// any id does not exist, the targets do not all share one parent, or
    /// their indices (sorted) are not a contiguous run once any unnamed
    /// hidden-whitespace sibling (W7) between them is tolerated — a host
    /// can never name one, since it has no View row (M16) — or the range
    /// is a top-level document's only root Element.
    fn remark(&mut self, targets: Vec<NodeId>) -> Result<(), Refusal> {
        if targets.is_empty() {
            return Err(refusal("Remark needs at least one target"));
        }

        let mut parent_path: Option<Vec<usize>> = None;
        let mut entries: Vec<(usize, Range<usize>, bool)> = Vec::with_capacity(targets.len());
        for id in targets {
            let node = find(&self.nodes, id).ok_or_else(|| refusal("no such Node"))?;
            let is_element = matches!(node.kind, NodeKind::Element { .. });
            let span = node.span.clone();
            let mut path = edit::locate(&self.nodes, id).expect("target just found by find");
            let index = path.pop().expect("path to a Node is never empty");
            match &parent_path {
                None => parent_path = Some(path),
                Some(p) if *p == path => {}
                _ => return Err(refusal("Remark targets must be adjacent siblings")),
            }
            entries.push((index, span, is_element));
        }
        let parent_path = parent_path.expect("targets is non-empty, so the loop ran at least once");

        entries.sort_by_key(|(index, _, _)| *index);
        let min_index = entries[0].0;
        let max_index = entries.last().expect("entries is non-empty").0;
        // A hidden-whitespace sibling (W7) left unnamed between two named
        // targets is tolerated, not a gap: View rows cannot show it (M16),
        // so a host can never name it — it travels along anyway, since
        // `apply_structural` below is given the whole `min_index..=
        // max_index` range regardless of which indices in it were named.
        let siblings = children_at(&self.nodes, &parent_path);
        let named: std::collections::HashSet<usize> =
            entries.iter().map(|(index, _, _)| *index).collect();
        for (index, sibling) in siblings
            .iter()
            .enumerate()
            .take(max_index + 1)
            .skip(min_index)
        {
            if !named.contains(&index) && !edit::is_hidden_whitespace(sibling) {
                return Err(refusal("Remark targets must be adjacent siblings"));
            }
        }

        if parent_path.is_empty() && entries.iter().any(|(_, _, is_element)| *is_element) {
            let root_elements = self
                .nodes
                .iter()
                .filter(|n| matches!(n.kind, NodeKind::Element { .. }))
                .count();
            if root_elements <= 1 {
                return Err(refusal("cannot remark the document's only root Element"));
            }
        }

        let start = entries[0].1.start;
        let end = entries.last().expect("entries is non-empty").1.end;
        let inner = self.text[start..end].to_string();
        if inner.contains("--") {
            return Err(refusal(
                "this already holds a comment or --, so it cannot become a comment",
            ));
        }

        let first_new_id = self.next_id;
        let (new_text, new_nodes) = edit::apply_structural(
            &self.text,
            start..end,
            format!("<!--{inner}-->"),
            &self.nodes,
            &parent_path,
            min_index..max_index + 1,
            &mut self.next_id,
        )?;
        let comment = first_new(&new_nodes, &parent_path, min_index, first_new_id);
        self.commit(new_text, new_nodes, comment);
        Ok(())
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
        let (span, content_span) = match find(&self.nodes, target) {
            Some(Node {
                kind:
                    NodeKind::Leaf(LeafKind::Comment {
                        span: content_span, ..
                    }),
                span,
                ..
            }) => (span.clone(), content_span.clone()),
            Some(_) => return Err(refusal("Unremark targets a Comment")),
            None => return Err(refusal("no such Node")),
        };
        let inner = self.text[content_span].to_string();
        let markup = inner.contains('<');
        if let Some(message) = xml::content_error(&inner) {
            return Err(refusal(message));
        }

        let mut parent_path = edit::locate(&self.nodes, target).expect("target just found by find");
        let index = parent_path.pop().expect("path to a Node is never empty");

        let first_new_id = self.next_id;
        let (new_text, new_nodes) = edit::apply_structural(
            &self.text,
            span,
            inner,
            &self.nodes,
            &parent_path,
            index..index + 1,
            &mut self.next_id,
        )
        .map_err(|_| match markup {
            true => cannot_stand(&parent_path),
            false => refusal("this comment holds no markup"),
        })?;
        let selected = first_new(&new_nodes, &parent_path, index, first_new_id)
            .or_else(|| self.selection_after_removal(&parent_path, index..index + 1, &new_nodes));
        self.commit(new_text, new_nodes, selected);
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
        let mut parent_path =
            edit::locate(&self.nodes, target).ok_or_else(|| refusal("no such Node"))?;
        let index = parent_path.pop().expect("path to a Node is never empty");
        let siblings = children_at(&self.nodes, &parent_path);

        let partner_index = match direction {
            MoveDirection::Up => {
                let target_leading_start =
                    edit::widen_for_leading_comments(siblings, &self.text, index);
                (0..target_leading_start)
                    .rev()
                    .find(|&i| !edit::is_hidden_whitespace(&siblings[i]))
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
                    .find(|&i| !edit::is_hidden_whitespace(&siblings[i]))
                    .map(|i| edit::widen_for_following_comments(siblings, &self.text, i))
            }
        }
        .ok_or_else(|| {
            refusal(match direction {
                MoveDirection::Up => "already the first among its siblings",
                MoveDirection::Down => "already the last among its siblings",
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

        let old_nodes = self.nodes.clone();
        let (new_text, new_nodes) = edit::apply_structural(
            &self.text,
            start..end,
            replacement,
            &old_nodes,
            &parent_path,
            lo_leading_start..hi_old_range_end,
            &mut self.next_id,
        )?;
        // Not every mix of comments on the two sides has a `splice` shape of
        // its own, and without one the Nodes would come back with new ids.
        // Both groups' places are known here: one first, one last.
        let hi_group = &siblings[hi_leading_start..hi_after_comment_index];
        let lo_group = &siblings[lo_leading_start..lo_after_comment_index];
        let after = siblings.len() - hi_after_comment_index;
        let lo_start = children_at(&new_nodes, &parent_path).len() - after - lo_group.len();
        let new_nodes = edit::carry_moved_ids(&new_nodes, &parent_path, lo_leading_start, hi_group)
            .and_then(|nodes| edit::carry_moved_ids(&nodes, &parent_path, lo_start, lo_group))
            .map_err(|_| edit::joins_texts())?;
        self.commit(new_text, new_nodes, self.selected);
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
    /// destination position. Only once both steps succeed are
    /// `self.text`/`self.nodes` updated — a Refusal at either one leaves
    /// the document exactly as it was.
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
            return Err(refusal("cannot move a Node to itself"));
        }
        let moved_node = find(&self.nodes, moved)
            .ok_or_else(|| refusal("no such Node"))?
            .clone();
        find(&self.nodes, target).ok_or_else(|| refusal("no such Node"))?;

        let moved_path = edit::locate(&self.nodes, moved).expect("target just found by find");
        let target_path_before =
            edit::locate(&self.nodes, target).expect("target just found by find");
        if target_path_before.starts_with(moved_path.as_slice()) {
            return Err(refusal(
                "cannot move a Node into itself or its own descendant",
            ));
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
                return Err(refusal("cannot move the document's only root Element"));
            }
        }

        let siblings = children_at(&self.nodes, &src_parent_path);
        let leading_start = edit::widen_for_leading_comments(siblings, &self.text, src_index);

        // M19: sweep forward over the moved Node's own Trailing comment,
        // if any, before M12's own Trailing-blank-lines sweep below — so
        // that sweep, when it runs, starts from the swallowed comment's
        // own index instead (mirrors M18's `delete_node` composition).
        let (comment_end, after_comment_index) =
            edit::widen_for_trailing_comment(siblings, &self.text, src_index, moved_node.span.end);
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
        let leading_text = self.text[splice_start..moved_node.span.start].to_string();
        let moved_plus_comment_text = self.text[moved_node.span.start..comment_end].to_string();
        let widened_text =
            (widened_end > comment_end).then(|| self.text[comment_end..widened_end].to_string());

        let old_nodes = self.nodes.clone();
        let (after_removal_text, after_removal_nodes) = edit::apply_structural(
            &self.text,
            splice_start..widened_end,
            String::new(),
            &old_nodes,
            &src_parent_path,
            leading_start..after_comment_index,
            &mut self.next_id,
        )?;

        let target_node = find(&after_removal_nodes, target)
            .ok_or_else(|| refusal("the move target was lost by removing the moved Node"))?;
        let target_path =
            edit::locate(&after_removal_nodes, target).expect("target just found by find");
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
        // hidden-whitespace edge cases. The comment itself, if any, is
        // always part of `moved_plus_comment_text` in both branches —
        // only the blank-line run is ever at risk.
        let dest_siblings = children_at(&after_removal_nodes, &dest_parent_path);
        let collides = matches!(
            dest_siblings.get(dest_old_range.end),
            Some(ws) if edit::is_hidden_whitespace(ws)
        );
        let tail_text = if collides {
            moved_plus_comment_text
        } else {
            format!(
                "{moved_plus_comment_text}{}",
                widened_text.unwrap_or_default()
            )
        };
        let insert_text = format!("{leading_text}{tail_text}");

        let before_insert_nodes = after_removal_nodes.clone();
        let (final_text, inserted_nodes) = edit::apply_structural(
            &after_removal_text,
            offset..offset,
            insert_text,
            &before_insert_nodes,
            &dest_parent_path,
            dest_old_range,
            &mut self.next_id,
        )?;

        let final_nodes =
            edit::carry_moved_ids(&inserted_nodes, &dest_parent_path, dest_index, &carried_old)
                .map_err(|_| edit::joins_texts())?;

        let gone = leading_start..after_comment_index;
        let selected = self.selection_after_removal(&src_parent_path, gone, &final_nodes);
        self.commit(final_text, final_nodes, selected);
        Ok(())
    }

    /// Windowed View rows, the total row count, and the selection (§The
    /// Session seam); a strict subset of the spec's full Snapshot, see
    /// `crate::snapshot`.
    pub fn snapshot(&self, range: Range<usize>) -> Snapshot {
        let all = view::rows(&self.nodes, &self.collapse, &self.text);
        let total_rows = all.len();
        let start = range.start.min(total_rows);
        let end = range.end.min(total_rows).max(start);
        let rows = all[start..end].iter().map(Into::into).collect();
        Snapshot {
            rows,
            total_rows,
            selection: self.selection(&all),
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            unsaved: self.history.unsaved(),
        }
    }

    /// `None` when nothing is selected, or the selected Node is gone.
    fn selection(&self, rows: &[view::Row]) -> Option<Selection> {
        let id = self.selected?;
        let path = edit::locate(&self.nodes, id)?;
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
            NodeKind::Leaf(LeafKind::Declaration { kind, span, .. }) => DetailBody::Declaration {
                kind: *kind,
                body: self.text[span.clone()].to_string(),
            },
        };
        Some(Selection {
            id,
            row: rows.iter().position(|row| row.node.id == id),
            breadcrumb,
            detail: Detail {
                body,
                trailing_comment: self.trailing_comment_at(siblings, index),
            },
        })
    }

    /// The live text, reflecting every committed edit (§Lossless round
    /// trip: unedited bytes are never touched).
    pub fn serialize(&self) -> String {
        self.text.clone()
    }

    /// `Copy` (M8): the target Node's own source text — not its Extent
    /// (§Extent: copy acts on the Node alone, same as Remark and Wrap, even
    /// after M9/M10 gave `delete_node` Trailing-blank-lines and
    /// leading-comments awareness).
    /// Read-only: never mutates the document; the host is responsible for
    /// the clipboard itself. Not an Intent — `dispatch`'s
    /// `Result<(), Refusal>` has nowhere to carry the returned text.
    pub fn copy(&self, target: NodeId) -> Result<String, Refusal> {
        let node = find(&self.nodes, target).ok_or_else(|| refusal("no such Node"))?;
        Ok(self.text[node.span.clone()].to_string())
    }

    /// `Cut` (M8): `copy`, then `delete_node`. Refused the same way each of
    /// those already refuses (a nonexistent id, or deleting the document's
    /// only root Element) — the document is left untouched by a refused
    /// `delete_node`, since `copy` never mutates it. The *returned* text
    /// stays the target's own text only (M9/M10 do not change `copy`), even
    /// though `delete_node` now also removes a following **Trailing blank
    /// lines** run and any leading comments from the document — the same
    /// asymmetry §Extent states.
    pub fn cut(&mut self, target: NodeId) -> Result<String, Refusal> {
        let text = self.copy(target)?;
        self.delete_node(target)?;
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

fn refusal(message: impl Into<String>) -> Refusal {
    Refusal {
        message: message.into(),
    }
}

/// Refuses what cannot be a tag or an **Attribute** name. For a host that
/// asks for the name first and the value after it.
pub fn check_name(name: &str) -> Result<(), Refusal> {
    if name.is_empty() {
        return Err(refusal("a name cannot be empty"));
    }
    if !xml::is_name(name) {
        return Err(refusal(format!("not a valid name: '{name}'")));
    }
    Ok(())
}

/// Why well-formed content was refused among the children of `parent_path`.
fn cannot_stand(parent_path: &[usize]) -> Refusal {
    refusal(if parent_path.is_empty() {
        "beside the root Element only comments and declarations can stand"
    } else {
        "text here would join the text beside it; edit that text instead"
    })
}

/// What `Session::attributes_of` returns.
type OpenTagAttributes = (Vec<(String, String)>, Vec<AttributeSpans>, usize);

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
                    tag,
                    close_tag_name_span: None,
                    ..
                } => {
                    return Err(refusal(format!(
                        "nothing can go inside <{tag}/>; it would have to be <{tag}></{tag}>"
                    )));
                }
                _ => return Err(refusal("only an Element can hold other Nodes")),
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

/// The first Node of `parent_path`'s children, from `index` on, that the
/// edit made.
fn first_new(
    nodes: &[Node],
    parent_path: &[usize],
    index: usize,
    first_new_id: u32,
) -> Option<NodeId> {
    children_at(nodes, parent_path)[index..]
        .iter()
        .find(|n| n.id.is_since(first_new_id) && !edit::is_hidden_whitespace(n))
        .map(|n| n.id)
}

/// `id` itself when it gives a View row; for a **Trailing comment**, the
/// Node it belongs to; for hidden whitespace, the next sibling that gives a
/// row, else the previous one, else the parent. `None` when there is no
/// such Node.
fn visible(nodes: &[Node], text: &str, id: NodeId) -> Option<NodeId> {
    let path = edit::locate(nodes, id)?;
    let (&index, parent_path) = path.split_last()?;
    let siblings = children_at(nodes, parent_path);
    let next = if edit::is_comment(&siblings[index]) {
        index..index + 1
    } else {
        index..siblings.len()
    };
    let near = next
        .chain((0..index).rev())
        .find(|&i| view::has_row(siblings, i, text));
    match near {
        Some(i) => Some(siblings[i].id),
        None => {
            let (&parent, grandparent_path) = parent_path.split_last()?;
            Some(children_at(nodes, grandparent_path)[parent].id)
        }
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
/// delete leaves no line of spaces behind: from the line break before it,
/// up to the one after it. On the document's first line there is none
/// before it, so there the lines after go up to the next one with content.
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
            let start = before.strip_suffix('\r').unwrap_or(before).len();
            let spaces = rest.len() - rest.trim_start_matches([' ', '\t']).len();
            start..span.end + spaces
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

/// Descends `path` from `nodes`, returning the children slice it names —
/// `nodes` itself for an empty `path` (a top-level target's own siblings).
fn children_at<'a>(nodes: &'a [Node], path: &[usize]) -> &'a [Node] {
    match path {
        [] => nodes,
        [first, rest @ ..] => children_at(&nodes[*first].children, rest),
    }
}
