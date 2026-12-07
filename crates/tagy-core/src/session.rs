//! The Session seam (§The Session seam): one Session per open document, the
//! only interface hosts use and the only seam tests drive.
//!
//! M1 supports exactly one Source format (XML, strict parse only) and two
//! read-only Intents. M2 adds the Edit pipeline and three mutating Intents
//! that never change Node count or order (§Edit pipeline). M3 adds three
//! more of the same shape — `EditComment`, `EditDeclaration`,
//! `RenameAttribute` — see `docs/plan/2026-12-07-tagy-core-m3-plan.md`. A
//! file that does not parse, or whose extension isn't recognized, is still
//! a hard load error — Repair and real Dialect detection are later work
//! (see `docs/plan/2026-12-07-tagy-core-m1-plan.md`, "Not in M1").

use crate::edit::{self, Refusal};
use crate::snapshot::Snapshot;
use crate::syntax::xml;
use crate::tree::node::{LeafKind, Node, NodeId, NodeKind};
use crate::tree::project;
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

/// M1's read-only Intents (select, toggle collapse) plus M2/M3's mutating
/// Intents (§The Session seam), each a content-only edit that never adds,
/// removes, or reorders a Node (§Edit pipeline): `EditText` targets a Text
/// node's content (CDATA included); `RenameTag` an Element's tag;
/// `SetAttribute`/`RemoveAttribute`/`RenameAttribute` an Element's
/// Attributes; `EditComment` a Comment's text; `EditDeclaration` a
/// Declaration's body. Insert/delete Node, Wrap/Unwrap, Remark, move/copy/
/// paste, search/filter, undo/redo are later work (see the M3 plan, "Not in
/// M3").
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
}

/// One open document (§Session). M1: XML, read-only. M2/M3: the six
/// content-only mutating Intents above.
#[derive(Debug)]
pub struct Session {
    /// Live source text: the original text with every committed edit
    /// applied. `serialize` returns it directly.
    text: String,
    nodes: Vec<Node>,
    collapse: CollapseState,
    selected: Option<NodeId>,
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
        let nodes = project::project(&root);
        Ok(Self {
            text: text.to_string(),
            nodes,
            collapse: CollapseState::default(),
            selected: None,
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
        }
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
        let old_nodes = self.nodes.clone();
        let (new_text, new_nodes) = edit::apply(&self.text, vec![(span, new_content)], |nodes| {
            edit::assert_same_shape_except(&old_nodes, nodes, id, &|old_kind, new_kind| match (
                old_kind, new_kind,
            ) {
                (
                    NodeKind::Leaf(LeafKind::Text { cdata: oc, .. }),
                    NodeKind::Leaf(LeafKind::Text { cdata: nc, .. }),
                ) if oc == nc => Ok(()),
                _ => Err(
                    "EditText must keep the Node a Text node with the same CDATA-ness".to_string(),
                ),
            })
        })?;
        self.text = new_text;
        self.nodes = new_nodes;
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
        let mut replacements = vec![(open_span, new_tag.clone())];
        if let Some(close_span) = close_span {
            replacements.push((close_span, new_tag.clone()));
        }
        let old_nodes = self.nodes.clone();
        let (new_text, new_nodes) = edit::apply(&self.text, replacements, |nodes| {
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
        self.text = new_text;
        self.nodes = new_nodes;
        Ok(())
    }

    /// `SetAttribute`: adds the Attribute when absent, edits its value when
    /// present. Rewrites the Element's whole open tag rather than only the
    /// touched Attribute's span (see the M2 plan's "Open questions").
    fn set_attribute(&mut self, id: NodeId, name: String, value: String) -> Result<(), Refusal> {
        let (tag, mut attributes, open_span, self_closing) =
            element_open_tag_parts(&self.nodes, id, "SetAttribute")?;
        if let Some(existing) = attributes.iter_mut().find(|(n, _)| *n == name) {
            existing.1 = value;
        } else {
            attributes.push((name, value));
        }
        self.rewrite_open_tag(
            id,
            &tag,
            attributes,
            self_closing,
            open_span,
            "SetAttribute",
        )
    }

    /// `RemoveAttribute`: drops the Attribute if present (a no-op, not a
    /// Refusal, if it is already absent). Same whole-open-tag rewrite as
    /// `SetAttribute`/`RenameAttribute`.
    fn remove_attribute(&mut self, id: NodeId, name: String) -> Result<(), Refusal> {
        let (tag, mut attributes, open_span, self_closing) =
            element_open_tag_parts(&self.nodes, id, "RemoveAttribute")?;
        attributes.retain(|(n, _)| *n != name);
        self.rewrite_open_tag(
            id,
            &tag,
            attributes,
            self_closing,
            open_span,
            "RemoveAttribute",
        )
    }

    /// Shared by `set_attribute`/`remove_attribute`/`rename_attribute`:
    /// splices the fully re-serialized open tag in and confirms the target
    /// Element kept its tag and ended up with exactly `attributes`.
    fn rewrite_open_tag(
        &mut self,
        id: NodeId,
        tag: &str,
        attributes: Vec<(String, String)>,
        self_closing: bool,
        open_span: Range<usize>,
        intent_name: &'static str,
    ) -> Result<(), Refusal> {
        let new_open_tag = render_open_tag(tag, &attributes, self_closing);
        let old_nodes = self.nodes.clone();
        let (new_text, new_nodes) =
            edit::apply(&self.text, vec![(open_span, new_open_tag)], |nodes| {
                edit::assert_same_shape_except(&old_nodes, nodes, id, &|old_kind, new_kind| match (
                    old_kind, new_kind,
                ) {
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
                })
            })?;
        self.text = new_text;
        self.nodes = new_nodes;
        Ok(())
    }

    /// `RenameAttribute`: keeps the Attribute's value, changes only its
    /// name. Refused when the Node isn't an Element, the old name is
    /// absent, or the new name is already present on the Element (a
    /// collision would silently drop the colliding value — refused instead,
    /// see the M3 plan's "Open questions"). Renaming a name to itself is a
    /// no-op, not a collision. Same whole-open-tag rewrite as
    /// `SetAttribute`/`RemoveAttribute`.
    fn rename_attribute(
        &mut self,
        id: NodeId,
        old_name: String,
        new_name: String,
    ) -> Result<(), Refusal> {
        let (tag, mut attributes, open_span, self_closing) =
            element_open_tag_parts(&self.nodes, id, "RenameAttribute")?;
        if !attributes.iter().any(|(n, _)| *n == old_name) {
            return Err(refusal(format!("no such Attribute '{old_name}'")));
        }
        if old_name != new_name && attributes.iter().any(|(n, _)| *n == new_name) {
            return Err(refusal(format!(
                "Attribute '{new_name}' already exists on this Element"
            )));
        }
        for (n, _) in attributes.iter_mut() {
            if *n == old_name {
                *n = new_name.clone();
            }
        }
        self.rewrite_open_tag(
            id,
            &tag,
            attributes,
            self_closing,
            open_span,
            "RenameAttribute",
        )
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
        if new_content.contains("--") {
            return Err(refusal("a Comment's content cannot contain '--'"));
        }
        let old_nodes = self.nodes.clone();
        let (new_text, new_nodes) = edit::apply(&self.text, vec![(span, new_content)], |nodes| {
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
        self.text = new_text;
        self.nodes = new_nodes;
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
        let (new_text, new_nodes) = edit::apply(&self.text, vec![(span, new_content)], |nodes| {
            edit::assert_same_shape_except(&old_nodes, nodes, id, &|old_kind, new_kind| match (
                old_kind, new_kind,
            ) {
                (
                    NodeKind::Leaf(LeafKind::Declaration { kind: ok, .. }),
                    NodeKind::Leaf(LeafKind::Declaration { kind: nk, .. }),
                ) if ok == nk => Ok(()),
                _ => Err(
                    "EditDeclaration must keep the Node a Declaration of the same kind".to_string(),
                ),
            })
        })?;
        self.text = new_text;
        self.nodes = new_nodes;
        Ok(())
    }

    pub fn selected(&self) -> Option<NodeId> {
        self.selected
    }

    /// Windowed View rows plus the total row count (§The Session seam); a
    /// strict subset of the spec's full Snapshot, see `crate::snapshot`.
    pub fn snapshot(&self, range: Range<usize>) -> Snapshot {
        let all = view::rows(&self.nodes, &self.collapse);
        let total_rows = all.len();
        let start = range.start.min(total_rows);
        let end = range.end.min(total_rows).max(start);
        let rows = all[start..end].iter().map(Into::into).collect();
        Snapshot { rows, total_rows }
    }

    /// The live text, reflecting every committed edit (§Lossless round
    /// trip: unedited bytes are never touched).
    pub fn serialize(&self) -> String {
        self.text.clone()
    }
}

fn refusal(message: impl Into<String>) -> Refusal {
    Refusal {
        message: message.into(),
    }
}

/// `(tag, Attributes, whole open-tag span, is self-closing)` — shared by
/// `set_attribute`/`remove_attribute` via `element_open_tag_parts`.
type OpenTagParts = (String, Vec<(String, String)>, Range<usize>, bool);

/// The target Element's tag, Attributes (owned, so the caller can edit its
/// own copy), whole open-tag span, and whether it is self-closing — or a
/// Refusal naming `intent_name` if the Node isn't found or isn't an Element.
fn element_open_tag_parts(
    nodes: &[Node],
    id: NodeId,
    intent_name: &'static str,
) -> Result<OpenTagParts, Refusal> {
    match find(nodes, id) {
        Some(Node {
            kind:
                NodeKind::Element {
                    tag,
                    attributes,
                    open_tag_span,
                    close_tag_name_span,
                    ..
                },
            ..
        }) => Ok((
            tag.clone(),
            attributes.clone(),
            open_tag_span.clone(),
            close_tag_name_span.is_none(),
        )),
        Some(_) => Err(refusal(format!("{intent_name} targets an Element"))),
        None => Err(refusal("no such Node")),
    }
}

/// Re-serializes an Element's open tag in full: `<tag name="value" ...>` or
/// `<tag name="value" .../>`. Used instead of touching only the one changed
/// Attribute's span (see the M2 plan's "Open questions") — every other
/// Attribute's original quoting/spacing on that tag is lost, only on that
/// one Element.
fn render_open_tag(tag: &str, attributes: &[(String, String)], self_closing: bool) -> String {
    let mut text = String::from("<");
    text.push_str(tag);
    for (name, value) in attributes {
        text.push(' ');
        text.push_str(name);
        text.push_str("=\"");
        text.push_str(value);
        text.push('"');
    }
    text.push_str(if self_closing { "/>" } else { ">" });
    text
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
