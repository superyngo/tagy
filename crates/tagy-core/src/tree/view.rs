//! View rows and the default collapse rule (W5 provisional, W8, W9,
//! §View rows and collapse).

use super::node::{DeclarationKind, LeafKind, Node, NodeId, NodeKind};
use std::collections::HashMap;

/// One row of the flattened tree, borrowing its Node: building the row's
/// text is left to `Session::snapshot`, which does it only for the rows
/// inside the host's window.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Row<'a> {
    pub node: &'a Node,
    pub depth: u32,
    pub fold: Option<Fold>,
}

/// Whether a row's children are shown. Only a row that has child rows to
/// show or hide has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fold {
    Expanded,
    Collapsed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
}

impl CollapseState {
    pub fn toggle(&mut self, id: NodeId, default_collapsed: bool) {
        let current = self.is_collapsed(id, default_collapsed);
        self.overrides.insert(id, !current);
    }

    pub fn is_collapsed(&self, id: NodeId, default_collapsed: bool) -> bool {
        self.overrides
            .get(&id)
            .copied()
            .unwrap_or(default_collapsed)
    }
}

/// An Element whose children include a non-whitespace Text node collapses
/// into one row by default; an element-only Element expands.
pub(crate) fn default_collapsed(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Element { .. } => node.children.iter().any(|c| match &c.kind {
            NodeKind::Leaf(LeafKind::Text { content, .. }) => !content.trim().is_empty(),
            _ => false,
        }),
        NodeKind::Leaf(_) => false,
    }
}

/// Flattens the Document tree's top-level Nodes into View rows, honoring
/// `collapse`. A hidden-whitespace Node (`edit::is_hidden_whitespace`, W7)
/// produces no row (M16); neither does a **Trailing comment**
/// (`edit::is_trailing_comment`, §Extent, M17) — `text` is the live
/// document text, needed to tell whether a Comment sits on the same source
/// line as its preceding sibling.
pub(crate) fn rows<'a>(nodes: &'a [Node], collapse: &CollapseState, text: &str) -> Vec<Row<'a>> {
    let mut out = Vec::new();
    push_siblings(nodes, 0, collapse, text, &mut out);
    out
}

fn push_siblings<'a>(
    siblings: &'a [Node],
    depth: u32,
    collapse: &CollapseState,
    text: &str,
    out: &mut Vec<Row<'a>>,
) {
    for index in 0..siblings.len() {
        push(siblings, index, depth, collapse, text, out);
    }
}

fn push<'a>(
    siblings: &'a [Node],
    index: usize,
    depth: u32,
    collapse: &CollapseState,
    text: &str,
    out: &mut Vec<Row<'a>>,
) {
    let node = &siblings[index];
    if !has_row(siblings, index, text) {
        return; // always a Leaf, so nothing to recurse into either
    }
    let fold = fold(node, collapse);
    out.push(Row { node, depth, fold });
    if fold == Some(Fold::Expanded) {
        push_siblings(&node.children, depth + 1, collapse, text, out);
    }
}

/// Whether `siblings[index]` gives a View row, when its parent is open:
/// hidden whitespace (W7, M16), a **Trailing comment** (M17) and the blank
/// before one (M23) do not.
pub(crate) fn has_row(siblings: &[Node], index: usize, text: &str) -> bool {
    !crate::edit::is_hidden_whitespace(&siblings[index])
        && !crate::edit::is_trailing_comment(siblings, index, text)
        && !(crate::edit::is_blank(&siblings[index])
            && index + 1 < siblings.len()
            && crate::edit::is_trailing_comment(siblings, index + 1, text))
}

/// `None` when `node` has no child row to show. Checking for hidden
/// whitespace is enough: the first other child always has a row, since a
/// **Trailing comment** needs a real sibling before it.
fn fold(node: &Node, collapse: &CollapseState) -> Option<Fold> {
    if node.children.iter().all(crate::edit::is_hidden_whitespace) {
        return None;
    }
    Some(if collapse.is_collapsed(node.id, default_collapsed(node)) {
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
            result.error.map(|e| e.message)
        );
        let (nodes, _next_id) = project(&xml::syntax_node(result.green));
        rows(&nodes, &CollapseState::default(), src)
            .iter()
            .map(|row| match &row.node.kind {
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
