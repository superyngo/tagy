//! Document tree node identity and shape (W8, §Document tree).

/// Identifies a **Node** within one loaded document. Opaque: callers must not
/// assume anything about the value beyond equality — only that `load`
/// assigns IDs in a stable, deterministic order (source order, depth-first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(u32);

impl NodeId {
    pub(crate) fn new(index: u32) -> Self {
        Self(index)
    }
}

/// A **Node**'s shape. Only an **Element** has children; every other Node is
/// a **Leaf node**: no tag, no Attributes, no children (§Document tree).
#[derive(Debug, Clone)]
pub enum NodeKind {
    Element {
        tag: String,
        /// Ordered, as written; unescaped (quotes stripped, entity refs kept
        /// raw — decoding is later work, M1 only displays them).
        attributes: Vec<(String, String)>,
    },
    Leaf(LeafKind),
}

#[derive(Debug, Clone)]
pub enum LeafKind {
    /// Character data. `cdata` is set for a CDATA section (§CDATA): same
    /// Node shape as any other Text node, written back inside its original
    /// `<![CDATA[ ]]>` shell (not M1's problem — M1 never writes).
    Text { content: String, cdata: bool },
    /// The text inside `<!-- -->`.
    Comment { content: String },
    /// A kind label plus raw text (§Document tree).
    Declaration {
        kind: DeclarationKind,
        content: String,
    },
}

/// M1 has exactly one kind, covering every `<? ?>`/`<!DOCTYPE>` construct the
/// XML parser produces. Splitting the full kind table (XML declaration,
/// DOCTYPE, processing instruction, front matter, ...) is later work — see
/// `docs/plan/2026-12-07-tagy-core-m1-plan.md`, "Not in M1".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclarationKind {
    Generic,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    pub children: Vec<Node>,
}
