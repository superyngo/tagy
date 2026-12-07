//! The Session seam (§The Session seam): one Session per open document, the
//! only interface hosts use and the only seam tests drive.
//!
//! M1 supports exactly one Source format (XML, strict parse only) and two
//! read-only Intents. A file that does not parse, or whose extension isn't
//! recognized, is a hard load error — Repair and real Dialect detection are
//! later work (see `docs/plan/2026-12-07-tagy-core-m1-plan.md`, "Not in M1").

use crate::snapshot::Snapshot;
use crate::syntax::xml;
use crate::tree::node::{Node, NodeId};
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

/// M1's first-wave Intents (§The Session seam): select and toggle collapse.
/// Every mutating Intent (edit text, rename tag, Attribute add/edit/rename/
/// remove, insert/delete Node, Wrap/Unwrap, ...) is later work.
#[derive(Debug, Clone, Copy)]
pub enum Intent {
    SelectNode(NodeId),
    ToggleCollapse(NodeId),
}

/// One open document (§Session). M1: XML, read-only.
#[derive(Debug)]
pub struct Session {
    /// Original source text. `serialize` returns it unchanged — M1 makes no
    /// edits, so there is nothing else to reconstruct it from.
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

    pub fn dispatch(&mut self, intent: Intent) {
        match intent {
            Intent::SelectNode(id) => self.selected = Some(id),
            Intent::ToggleCollapse(id) => {
                if let Some(node) = find(&self.nodes, id) {
                    let default = view::default_collapsed(node);
                    self.collapse.toggle(id, default);
                }
            }
        }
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

    /// Must equal the original text, unchanged, in M1 (no edits are possible
    /// yet).
    pub fn serialize(&self) -> String {
        self.text.clone()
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
