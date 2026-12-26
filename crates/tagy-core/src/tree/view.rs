//! View rows and the default collapse rule (W5 provisional, W8, W9,
//! §View rows and collapse).

use super::node::{DeclarationKind, Found, LeafKind, Node, NodeId, NodeKind};
use crate::syntax::{markdown, SourceFormat};
use std::collections::{HashMap, HashSet};

/// One row of the flattened tree. It owns what it has, so that a `Session`
/// can keep the list; [`node_of`] finds its Node, which only the rows inside
/// the host's window need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Row {
    pub id: NodeId,
    pub depth: u32,
    pub fold: Option<Fold>,
    /// Among the siblings, those without a row too.
    index: u32,
    /// The row of the parent; at depth 0 there is none.
    parent: u32,
}

impl Row {
    /// The index of the parent's row; `depth` is more than 0.
    pub fn parent(&self) -> usize {
        debug_assert!(self.depth > 0);
        self.parent as usize
    }
}

/// Whether a row's children are shown. Only a row that has child rows to
/// show or hide has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Fold {
    Expanded,
    Collapsed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ViewRowKind {
    Element,
    Text { cdata: bool },
    Comment,
    Declaration(DeclarationKind),
}

/// Session-only view state: which Element Nodes are collapsed, overriding
/// the default collapse rule. Never written to the document (§View rows and
/// collapse); keyed by Node ID (§Node identity).
#[derive(Debug, Default)]
pub struct CollapseState {
    overrides: HashMap<NodeId, bool>,
    /// What the user last asked for the whole tree; it takes the place of
    /// the default rule, also for Nodes that come later.
    all: Option<bool>,
}

impl CollapseState {
    pub fn set(&mut self, id: NodeId, collapsed: bool) {
        self.overrides.insert(id, collapsed);
    }

    pub fn set_all(&mut self, collapsed: bool) {
        self.overrides.clear();
        self.all = Some(collapsed);
    }

    pub fn is_collapsed(&self, id: NodeId, default_collapsed: bool) -> bool {
        let by_id = self.overrides.get(&id).copied();
        by_id.or(self.all).unwrap_or(default_collapsed)
    }
}

/// The view while the **Filter** is on. It has its own open and closed
/// state, so ending it gives the tree back as it was.
#[derive(Debug, Default)]
pub(crate) struct Filter {
    collapse: CollapseState,
    /// Opened when nothing inside was shown for itself: these show all
    /// their children.
    whole: HashSet<NodeId>,
}

impl Filter {
    pub fn set(&mut self, node: (NodeId, Found), collapsed: bool) {
        let (id, found) = node;
        self.collapse.set(id, collapsed);
        if !collapsed && !found.shows_inside() {
            self.whole.insert(id);
        }
    }

    pub fn set_all(&mut self, collapsed: bool) {
        self.collapse.set_all(collapsed);
    }

    /// Whether the children of `parent` are all shown.
    pub fn is_whole(&self, parent: &Node) -> bool {
        self.whole.contains(&parent.id)
    }

    /// An Element with nothing to show inside is closed; others are open
    /// until the user closes them.
    fn is_collapsed(&self, node: &Node) -> bool {
        !(self.is_whole(node) || node.found.shows_inside())
            || self.collapse.is_collapsed(node.id, false)
    }
}

/// An Element whose children include a non-whitespace Text node collapses
/// into one row by default; an element-only Element expands. In Markdown,
/// one with blocks in it expands, also beside text.
fn default_collapsed(node: &Node, format: SourceFormat) -> bool {
    if format == SourceFormat::Markdown {
        return markdown::is_line(node);
    }
    match &node.kind {
        NodeKind::Element { .. } => node.children.iter().any(|c| match &c.kind {
            NodeKind::Leaf(LeafKind::Text { content, .. }) => {
                !content.chars().all(char::is_whitespace)
            }
            _ => false,
        }),
        NodeKind::Leaf(_) => false,
    }
}

/// What decides which Nodes have a row. `text` is the live document text,
/// needed to tell whether a Comment sits on the same source line as its
/// preceding sibling.
pub(crate) struct View<'a> {
    pub text: &'a str,
    pub format: SourceFormat,
    pub collapse: &'a CollapseState,
    pub comments_hidden: bool,
    pub filter: Option<&'a Filter>,
}

impl View<'_> {
    pub fn is_collapsed(&self, node: &Node) -> bool {
        match self.filter {
            Some(filter) => filter.is_collapsed(node),
            None => self
                .collapse
                .is_collapsed(node.id, default_collapsed(node, self.format)),
        }
    }

    /// Whether opening `node` shows more, without a Node that the **Filter**
    /// hides.
    pub fn can_open(&self, node: &Node) -> bool {
        fold(node, self) == Some(Fold::Collapsed)
            && self
                .filter
                .is_none_or(|filter| filter.is_whole(node) || node.found.shows_inside())
    }
}

/// Flattens the Document tree's top-level Nodes into View rows, honoring
/// `view`. A hidden-whitespace Node (`edit::is_hidden_whitespace`, W7)
/// produces no row (M16); neither does a **Trailing comment**
/// (`edit::is_trailing_comment`, §Extent, M17).
pub(crate) fn rows(nodes: &[Node], view: &View) -> Vec<Row> {
    let mut out = Vec::new();
    push_siblings(nodes, (0, 0), false, view, &mut out);
    out
}

/// `parent` is the row of their parent. With the **Filter** on only what it
/// shows, but every sibling when their parent is `whole`.
fn push_siblings(
    siblings: &[Node],
    (depth, parent): (u32, u32),
    whole: bool,
    view: &View,
    out: &mut Vec<Row>,
) {
    for (index, node) in siblings.iter().enumerate() {
        let is_filtered_out = view.filter.is_some() && !whole && !node.found.in_filter();
        if is_filtered_out || !has_row(siblings, index, view.text, view.comments_hidden) {
            continue;
        }
        let fold = fold(node, view);
        let row = out.len() as u32;
        out.push(Row {
            id: node.id,
            depth,
            fold,
            index: index as u32,
            parent,
        });
        if fold == Some(Fold::Expanded) {
            let whole = view.filter.is_some_and(|filter| filter.is_whole(node));
            push_siblings(&node.children, (depth + 1, row), whole, view, out);
        }
    }
}

/// The Node of `row`, one of the `rows` of `nodes`.
pub(crate) fn node_of<'a>(nodes: &'a [Node], rows: &[Row], row: &Row) -> &'a Node {
    let siblings = match row.depth {
        0 => nodes,
        _ => &node_of(nodes, rows, &rows[row.parent as usize]).children,
    };
    &siblings[row.index as usize]
}

/// Whether `siblings[index]` gives a View row, when its parent is open:
/// hidden whitespace (W7, M16), a **Trailing comment** (M17) and the blank
/// before one (M23) do not, nor does any Comment with `comments_hidden`.
pub(crate) fn has_row(siblings: &[Node], index: usize, text: &str, comments_hidden: bool) -> bool {
    !(comments_hidden && crate::edit::is_comment(&siblings[index]))
        && !crate::edit::is_hidden_whitespace(&siblings[index])
        && !crate::edit::is_trailing_comment(siblings, index, text)
        && !(crate::edit::is_blank(&siblings[index])
            && index + 1 < siblings.len()
            && crate::edit::is_trailing_comment(siblings, index + 1, text))
}

/// `None` when `node` has no child row to show. Checking for hidden
/// whitespace and hidden Comments is enough: the first other child always
/// has a row, since a **Trailing comment** needs such a sibling before it.
pub(crate) fn fold(node: &Node, view: &View) -> Option<Fold> {
    let nothing_to_show = node.children.iter().all(|child| {
        crate::edit::is_hidden_whitespace(child)
            || view.comments_hidden && crate::edit::is_comment(child)
    });
    if nothing_to_show {
        return None;
    }
    Some(if view.is_collapsed(node) {
        Fold::Collapsed
    } else {
        Fold::Expanded
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::xml;
    use crate::tree::project::project;

    /// `(tag, depth)` per row; the tag is empty for a Leaf node.
    fn rows_for(src: &str) -> Vec<(String, u32)> {
        let result = xml::parse(src);
        assert!(
            result.error.is_none(),
            "unexpected parse error: {:?}",
            result.error.map(|e| e.reason)
        );
        let (nodes, _next_id) = project(&xml::syntax_node(result.green), SourceFormat::Xml);
        let view = View {
            text: src,
            format: SourceFormat::Xml,
            collapse: &CollapseState::default(),
            comments_hidden: false,
            filter: None,
        };
        let all = rows(&nodes, &view);
        all.iter()
            .map(|row| match &node_of(&nodes, &all, row).kind {
                NodeKind::Element { tag, .. } => (tag.clone(), row.depth),
                NodeKind::Leaf(_) => (String::new(), row.depth),
            })
            .collect()
    }

    #[test]
    fn mixed_content_element_collapses_by_default() {
        let all = rows_for(include_str!("../../tests/fixtures/basic.xml"));
        let title_idx = all
            .iter()
            .position(|(tag, _)| tag == "title")
            .expect("title row");
        // Collapsed: no row for its Text child follows at a deeper depth.
        if let Some(next) = all.get(title_idx + 1) {
            assert!(
                next.1 <= all[title_idx].1,
                "title's Text child should not have its own row"
            );
        }
    }

    #[test]
    fn element_only_children_expand_by_default() {
        let all = rows_for(include_str!("../../tests/fixtures/basic.xml"));
        let book_idx = all
            .iter()
            .position(|(tag, _)| tag == "book")
            .expect("book row");
        let next = &all[book_idx + 1];
        assert_eq!(
            next.1,
            all[book_idx].1 + 1,
            "book is element-only, expected to expand"
        );
    }
}
