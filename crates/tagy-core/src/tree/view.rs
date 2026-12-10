//! View rows and the default collapse rule (W5 provisional, W8, W9,
//! §View rows and collapse).

use super::node::{DeclarationKind, LeafKind, Node, NodeId, NodeKind};
use std::collections::HashMap;

/// One row of the flattened tree. An Element row shows the tag and
/// Attributes on one line; the host truncates to its width (§View rows and
/// collapse) — `text` here is untruncated.
#[derive(Debug, Clone)]
pub struct ViewRow {
    pub id: NodeId,
    pub depth: u32,
    pub kind: ViewRowKind,
    pub text: String,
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
pub fn rows(nodes: &[Node], collapse: &CollapseState, text: &str) -> Vec<ViewRow> {
    let mut out = Vec::new();
    push_siblings(nodes, 0, collapse, text, &mut out);
    out
}

fn push_siblings(
    siblings: &[Node],
    depth: u32,
    collapse: &CollapseState,
    text: &str,
    out: &mut Vec<ViewRow>,
) {
    for index in 0..siblings.len() {
        push(siblings, index, depth, collapse, text, out);
    }
}

fn push(
    siblings: &[Node],
    index: usize,
    depth: u32,
    collapse: &CollapseState,
    text: &str,
    out: &mut Vec<ViewRow>,
) {
    let node = &siblings[index];
    if crate::edit::is_hidden_whitespace(node) {
        return; // W7: no row; always a Leaf, so nothing to recurse into either (M16)
    }
    if crate::edit::is_trailing_comment(siblings, index, text) {
        return; // M17: no row; always a Leaf, so nothing to recurse into either
    }
    let is_element = matches!(node.kind, NodeKind::Element { .. });
    out.push(view_row(node, depth));
    if is_element && !collapse.is_collapsed(node.id, default_collapsed(node)) {
        push_siblings(&node.children, depth + 1, collapse, text, out);
    }
}

fn view_row(node: &Node, depth: u32) -> ViewRow {
    match &node.kind {
        NodeKind::Element {
            tag, attributes, ..
        } => ViewRow {
            id: node.id,
            depth,
            kind: ViewRowKind::Element,
            text: element_text(tag, attributes),
        },
        NodeKind::Leaf(LeafKind::Text { content, cdata, .. }) => ViewRow {
            id: node.id,
            depth,
            kind: ViewRowKind::Text { cdata: *cdata },
            text: content.clone(),
        },
        NodeKind::Leaf(LeafKind::Comment { content, .. }) => ViewRow {
            id: node.id,
            depth,
            kind: ViewRowKind::Comment,
            text: content.clone(),
        },
        NodeKind::Leaf(LeafKind::Declaration { kind, content, .. }) => ViewRow {
            id: node.id,
            depth,
            kind: ViewRowKind::Declaration(*kind),
            text: content.clone(),
        },
    }
}

fn element_text(tag: &str, attributes: &[(String, String)]) -> String {
    let mut text = tag.to_string();
    for (name, value) in attributes {
        text.push(' ');
        text.push_str(name);
        text.push_str("=\"");
        text.push_str(value);
        text.push('"');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::xml;
    use crate::tree::project::project;

    fn rows_for(src: &str) -> Vec<ViewRow> {
        let result = xml::parse(src);
        assert!(
            result.error.is_none(),
            "unexpected parse error: {:?}",
            result.error.map(|e| e.message)
        );
        let (nodes, _next_id) = project(&xml::syntax_node(result.green));
        rows(&nodes, &CollapseState::default(), src)
    }

    #[test]
    fn mixed_content_element_collapses_by_default() {
        let all = rows_for(include_str!("../../tests/fixtures/basic.xml"));
        let title_idx = all
            .iter()
            .position(|r| r.kind == ViewRowKind::Element && r.text == "title")
            .expect("title row");
        // Collapsed: no row for its Text child follows at a deeper depth.
        if let Some(next) = all.get(title_idx + 1) {
            assert!(
                next.depth <= all[title_idx].depth,
                "title's Text child should not have its own row"
            );
        }
    }

    #[test]
    fn element_only_children_expand_by_default() {
        let all = rows_for(include_str!("../../tests/fixtures/basic.xml"));
        let book_idx = all
            .iter()
            .position(|r| r.kind == ViewRowKind::Element && r.text.starts_with("book "))
            .expect("book row");
        let next = &all[book_idx + 1];
        assert_eq!(
            next.depth,
            all[book_idx].depth + 1,
            "book is element-only, expected to expand"
        );
    }
}
