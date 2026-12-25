//! Document tree node identity and shape (W8, §Document tree).

use std::ops::Range;

/// Identifies a **Node** within one loaded document. Opaque: callers must not
/// assume anything about the value beyond equality — only that `load`
/// assigns IDs in a stable, deterministic order (source order, depth-first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct NodeId(u32);

impl NodeId {
    pub(crate) fn new(index: u32) -> Self {
        Self(index)
    }

    /// For a list with a place for each id handed out so far.
    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }

    /// Whether this id was handed out at or after `next_id`.
    pub(crate) fn is_since(self, next_id: u32) -> bool {
        self.0 >= next_id
    }
}

/// A **Node**'s shape. Only an **Element** has children; every other Node is
/// a **Leaf node**: no tag, no Attributes, no children (§Document tree).
///
/// Every span below is a byte range into the Session's source text. An edit
/// projects the Nodes it touches again and moves the spans of every Node
/// after them ([`Node::shift`]).
#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind {
    Element {
        tag: String,
        /// Ordered, as written; unescaped (quotes stripped, entity refs kept
        /// raw — decoding is later work, M1 only displays them).
        attributes: Vec<(String, String)>,
        /// Span of the open tag's Name, e.g. `name` in `<name attr="v">`
        /// (`RenameTag`).
        open_tag_name_span: Range<usize>,
        /// Span of the close tag's Name; `None` for a self-closing Element,
        /// and where HTML lets it out (`RenameTag`).
        close_tag_name_span: Option<Range<usize>>,
        /// It is one tag with nothing inside: `<name/>`, or in HTML `<br>`.
        empty: bool,
        /// What it says about the white space inside: whether that is
        /// content. `None`: as around it.
        preserves: Option<bool>,
        /// Span of the whole open tag, e.g. `<name attr="v">` or
        /// `<name attr="v"/>`. The **Attribute** Intents parse it again for
        /// the places of its Attributes.
        open_tag_span: Range<usize>,
    },
    Leaf(LeafKind),
}

#[derive(Debug, Clone, PartialEq)]
pub enum LeafKind {
    /// Character data. `cdata` is set for a CDATA section (§CDATA): same
    /// Node shape as any other Text node, written back inside its original
    /// `<![CDATA[ ]]>` shell. `span` is the content only, inside the
    /// `<![CDATA[`/`]]>` shell for a CDATA section or bare for plain text
    /// (`EditText`).
    Text {
        content: String,
        cdata: bool,
        /// Inside `xml:space="preserve"`, where white space is content:
        /// `project::mark_space`.
        preserved: bool,
        span: Range<usize>,
    },
    /// The text inside `<!-- -->`. `span` is the content only, inside the
    /// `<!--`/`-->` delimiters (`EditComment`).
    Comment { content: String, span: Range<usize> },
    /// A kind label plus raw text (§Document tree). `content` is the whole
    /// Node's raw text, delimiters included — used for display only.
    /// `span` is the body only, excluding the opening/closing delimiter
    /// (`<?`/`?>` for an XML declaration or PI, `<!DOCTYPE`/`>` for a
    /// DOCTYPE) — `EditDeclaration` replaces only this span, so the
    /// delimiters always survive by construction.
    Declaration {
        kind: DeclarationKind,
        content: String,
        span: Range<usize>,
    },
}

/// M1 has exactly one kind, covering every `<? ?>`/`<!DOCTYPE>` construct the
/// XML parser produces. Splitting the full kind table (XML declaration,
/// DOCTYPE, processing instruction, front matter, ...) is later work — see
/// `docs/plan/2026-12-07-tagy-core-m1-plan.md`, "Not in M1".
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeclarationKind {
    Generic,
}

/// What the search found (`search.rs`). All zero while there is none.
///
/// One number, which fits in the gap beside a [`NodeId`]: every row drawn
/// walks through the Nodes, and larger ones make that slower.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Found(u32);

impl Found {
    const MATCHES: u32 = 1 << 31;
    const SHOWN: u32 = 1 << 30;
    const SHOWS_INSIDE: u32 = 1 << 29;
    const INSIDE: u32 = Self::SHOWS_INSIDE - 1;

    /// For a Node with these children, which are done.
    pub fn new(matches: bool, shown: bool, children: &[Node]) -> Self {
        let mut found = 0;
        for child in children {
            found += child.found.total() as u32;
        }
        debug_assert!(found <= Self::INSIDE, "far more Nodes than fit in memory");
        for (is_set, flag) in [
            (matches, Self::MATCHES),
            (shown, Self::SHOWN),
            (
                children.iter().any(|c| c.found.in_filter()),
                Self::SHOWS_INSIDE,
            ),
        ] {
            if is_set {
                found |= flag;
            }
        }
        Self(found)
    }

    /// This one again, after its children changed.
    pub fn with_children(self, children: &[Node]) -> Self {
        Self::new(self.matches(), self.0 & Self::SHOWN != 0, children)
    }

    /// Whether this Node is a **Match**.
    pub fn matches(self) -> bool {
        self.0 & Self::MATCHES != 0
    }

    /// How many Matches are inside it.
    pub fn inside(self) -> usize {
        (self.0 & Self::INSIDE) as usize
    }

    pub fn total(self) -> usize {
        usize::from(self.matches()) + self.inside()
    }

    /// Whether the **Filter** shows this Node: for itself, or for one
    /// inside it.
    pub fn in_filter(self) -> bool {
        self.0 & (Self::SHOWN | Self::SHOWS_INSIDE) != 0
    }

    /// Whether the **Filter** shows a Node inside this one for itself.
    pub fn shows_inside(self) -> bool {
        self.0 & Self::SHOWS_INSIDE != 0
    }
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub(crate) found: Found,
    pub kind: NodeKind,
    pub children: Vec<Node>,
    /// The whole Node's own span, delimiters included (an Element's open
    /// tag through its close tag; a Comment's `<!--`/`-->`; a Declaration's
    /// `<?`/`?>` or `<!DOCTYPE`/`>`; a CDATA Text node's `<![CDATA[`/`]]>`
    /// shell; a plain Text node's own content, which has no delimiter).
    /// Distinct from each Leaf's own content-only `span` above, which never
    /// includes a delimiter — `InsertNode`/`DeleteNode` splice at this span
    /// instead (§Edit pipeline, §Node identity).
    pub span: Range<usize>,
}

impl Node {
    /// Moves every span in this Node and its subtree.
    pub(crate) fn shift(&mut self, by: isize) {
        shift(&mut self.span, by);
        match &mut self.kind {
            NodeKind::Element {
                open_tag_name_span,
                close_tag_name_span,
                open_tag_span,
                ..
            } => {
                shift(open_tag_name_span, by);
                shift(open_tag_span, by);
                if let Some(span) = close_tag_name_span {
                    shift(span, by);
                }
            }
            NodeKind::Leaf(
                LeafKind::Text { span, .. }
                | LeafKind::Comment { span, .. }
                | LeafKind::Declaration { span, .. },
            ) => shift(span, by),
        }
        for child in &mut self.children {
            child.shift(by);
        }
    }

    /// Moves only where this Element ends: something inside it grew.
    pub(crate) fn shift_end(&mut self, by: isize) {
        self.span.end = self.span.end.wrapping_add_signed(by);
        if let NodeKind::Element {
            close_tag_name_span: Some(span),
            ..
        } = &mut self.kind
        {
            shift(span, by);
        }
    }
}

fn shift(span: &mut Range<usize>, by: isize) {
    span.start = span.start.wrapping_add_signed(by);
    span.end = span.end.wrapping_add_signed(by);
}
