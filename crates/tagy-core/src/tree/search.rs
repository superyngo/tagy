//! Search: which Nodes are a **Match**, and where in their text.
//!
//! Every Node keeps whether it is one and how many are inside it, so an edit
//! counts only the part it parsed again, and stepping from Match to Match
//! needs no list of them.

use super::node::{Found, LeafKind, Node, NodeId, NodeKind};
use super::view;
use crate::edit::{self, Run};
use std::collections::HashSet;
use std::ops::Range;

/// What is searched for, and among which rows.
#[derive(Debug, Default)]
pub(crate) struct Search {
    text: String,
    lowered: String,
    pub comments_hidden: bool,
    /// Nodes the **Filter** shows although they are no Match: edited or new
    /// since it was turned on.
    pub kept: HashSet<NodeId>,
}

impl Search {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_on(&self) -> bool {
        !self.text.is_empty()
    }

    /// `count_all` has to follow.
    pub fn set_text(&mut self, text: String) {
        self.lowered = String::new();
        lower(&text, &mut self.lowered);
        self.text = text;
    }

    /// Searches every Node again.
    pub fn count_all(&self, nodes: &mut [Node], source: &str) {
        if !self.is_on() {
            clear(nodes);
            return;
        }
        self.count(nodes, source, &mut Buffers::default());
    }

    /// Whether a new search would find the same.
    pub fn is_counted(&self, nodes: &[Node], source: &str) -> bool {
        fn same(a: &[Node], b: &[Node]) -> bool {
            let pairs = || a.iter().zip(b);
            pairs().all(|(a, b)| a.found == b.found && same(&a.children, &b.children))
        }
        let mut fresh = nodes.to_vec();
        self.count_all(&mut fresh, source);
        same(nodes, &fresh)
    }

    /// Searches again what an edit changed: the Nodes now in `run`, and the
    /// two on either side, whose **Trailing comment** or row can depend on
    /// it.
    pub fn count_run(&self, nodes: &mut [Node], source: &str, run: &Run) {
        if !self.is_on() {
            return;
        }
        let buffers = &mut Buffers::default();
        let siblings = children_mut(nodes, &run.parent_path);
        let from = run.range.start.saturating_sub(2);
        let to = (run.range.end + 2).min(siblings.len());
        for index in from..to {
            if run.range.contains(&index) && !run.tags_only {
                self.count(&mut siblings[index].children, source, buffers);
            }
            self.find(siblings, index, source, buffers);
        }
        for depth in (1..=run.parent_path.len()).rev() {
            let (&index, path) = run.parent_path[..depth].split_last().expect("not empty");
            let node = &mut children_mut(nodes, path)[index];
            node.found = node.found.with_children(&node.children);
        }
    }

    /// Has the **Filter** show the Node at `path`, Match or not.
    pub fn keep(&mut self, nodes: &mut [Node], source: &str, path: &[usize]) {
        self.kept.insert(edit::node_at(nodes, path).id);
        let (&index, parent_path) = path.split_last().expect("path to a Node is never empty");
        let run = Run {
            parent_path: parent_path.to_vec(),
            range: index..index + 1,
            tags_only: true,
        };
        self.count_run(nodes, source, &run);
    }

    fn count(&self, siblings: &mut [Node], source: &str, buffers: &mut Buffers) {
        for index in 0..siblings.len() {
            self.count(&mut siblings[index].children, source, buffers);
            self.find(siblings, index, source, buffers);
        }
    }

    /// Searches one Node, whose children are done.
    fn find(&self, siblings: &mut [Node], index: usize, source: &str, buffers: &mut Buffers) {
        let matches = self.matches(siblings, index, source, buffers);
        let node = &siblings[index];
        let shown = matches
            || self.kept.contains(&node.id)
                && view::has_row(siblings, index, source, self.comments_hidden);
        siblings[index].found = Found::new(matches, shown, &node.children);
    }

    /// Whether the row of `siblings[index]` has the text, or its **Trailing
    /// comment**, which has no row of its own.
    fn matches(
        &self,
        siblings: &[Node],
        index: usize,
        source: &str,
        buffers: &mut Buffers,
    ) -> bool {
        if !view::has_row(siblings, index, source, self.comments_hidden) {
            return false;
        }
        self.found_in(&siblings[index], buffers)
            || edit::trailing_comment_of(siblings, index, source)
                .is_some_and(|comment| self.found_in(&siblings[comment], buffers))
    }

    fn found_in(&self, node: &Node, Buffers { row, lowered }: &mut Buffers) -> bool {
        lowered.clear();
        match leaf_text(node) {
            Some(text) => lower(text, lowered),
            None => {
                row.clear();
                push_row_text(node, row);
                lower(row, lowered);
            }
        }
        lowered.contains(&self.lowered)
    }

    /// Where the text is in a row's `text`.
    pub fn places(&self, text: &str) -> Vec<Range<usize>> {
        if !self.is_on() {
            return Vec::new();
        }
        let mut lowered = String::new();
        // For each byte of `lowered`, the character of `text` it is from.
        let mut from = Vec::new();
        for (at, c) in text.char_indices() {
            lowered.extend(c.to_lowercase());
            from.resize(lowered.len(), at..at + c.len_utf8());
        }
        lowered
            .match_indices(&self.lowered)
            .map(|(at, found)| from[at].start..from[at + found.len() - 1].end)
            .collect()
    }
}

/// Skips what has nothing to clear.
fn clear(nodes: &mut [Node]) {
    for node in nodes {
        if std::mem::take(&mut node.found) != Found::default() {
            clear(&mut node.children);
        }
    }
}

#[derive(Default)]
struct Buffers {
    row: String,
    lowered: String,
}

/// Appends `text` in lower case, one character at a time: the same letter
/// gives the same result wherever it stands.
fn lower(text: &str, out: &mut String) {
    if text.is_ascii() {
        let start = out.len();
        out.push_str(text);
        out[start..].make_ascii_lowercase();
    } else {
        out.extend(text.chars().flat_map(char::to_lowercase));
    }
}

/// What the row of `node` shows.
pub(crate) fn row_text(node: &Node) -> String {
    let mut text = String::new();
    push_row_text(node, &mut text);
    text
}

fn push_row_text(node: &Node, out: &mut String) {
    match &node.kind {
        NodeKind::Element {
            tag, attributes, ..
        } => {
            out.push_str(tag);
            for (name, value) in attributes {
                for part in [" ", name, "=\"", value, "\""] {
                    out.push_str(part);
                }
            }
        }
        NodeKind::Leaf(_) => out.push_str(leaf_text(node).unwrap_or_default()),
    }
}

fn leaf_text(node: &Node) -> Option<&str> {
    match &node.kind {
        NodeKind::Element { .. } => None,
        NodeKind::Leaf(
            LeafKind::Text { content, .. }
            | LeafKind::Comment { content, .. }
            | LeafKind::Declaration { content, .. },
        ) => Some(content),
    }
}

/// How many Matches there are in `nodes`.
pub(crate) fn total(nodes: &[Node]) -> usize {
    nodes.iter().map(|node| node.found.total()).sum()
}

/// How many Matches come before the Node at `path`, in document order.
pub(crate) fn before(mut nodes: &[Node], path: &[usize]) -> usize {
    let mut count = 0;
    for (depth, &index) in path.iter().enumerate() {
        count += total(&nodes[..index]);
        if depth + 1 < path.len() {
            count += usize::from(nodes[index].found.matches());
        }
        nodes = &nodes[index].children;
    }
    count
}

/// Where the Match with `number` matches before it is.
pub(crate) fn nth(mut nodes: &[Node], mut number: usize) -> Option<Vec<usize>> {
    let mut path = Vec::new();
    loop {
        let index = nodes.iter().position(|node| {
            let here = node.found.total();
            let inside = number < here;
            if !inside {
                number -= here;
            }
            inside
        })?;
        path.push(index);
        let matches = nodes[index].found.matches();
        if matches && number == 0 {
            return Some(path);
        }
        number -= usize::from(matches);
        nodes = &nodes[index].children;
    }
}

fn children_mut<'a>(nodes: &'a mut [Node], path: &[usize]) -> &'a mut [Node] {
    match path {
        [] => nodes,
        [first, rest @ ..] => children_mut(&mut nodes[*first].children, rest),
    }
}
