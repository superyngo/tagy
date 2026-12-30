//! Search: which Nodes are a **Match**, and where in their text.
//!
//! Every Node keeps whether it is one and how many are inside it, so an edit
//! counts only the part it parsed again, and stepping from Match to Match
//! needs no list of them.

use super::node::{Found, LeafKind, Node, NodeId, NodeKind};
use super::view;
use crate::colors::{self, ColorKind, Colored};
use crate::edit::{self, Run};
use std::collections::HashSet;
use std::ops::Range;

/// The most bytes that `short_contains` is for.
const SHORT: usize = 256;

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
        self.count(nodes, source, &mut String::new());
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
    /// it. `respaced`: also inside a run of only tags.
    pub fn count_run(&self, nodes: &mut [Node], source: &str, run: &Run, respaced: bool) {
        if !self.is_on() {
            return;
        }
        let lowered = &mut String::new();
        let siblings = children_mut(nodes, &run.parent_path);
        let from = run.range.start.saturating_sub(2);
        let to = (run.range.end + 2).min(siblings.len());
        for index in from..to {
            if run.range.contains(&index) && (respaced || !run.tags_only) {
                self.count(&mut siblings[index].children, source, lowered);
            }
            self.find(siblings, index, source, lowered);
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
        self.count_run(nodes, source, &run, false);
    }

    fn count(&self, siblings: &mut [Node], source: &str, lowered: &mut String) {
        for index in 0..siblings.len() {
            self.count(&mut siblings[index].children, source, lowered);
            self.find(siblings, index, source, lowered);
        }
    }

    /// Searches one Node, whose children are done.
    fn find(&self, siblings: &mut [Node], index: usize, source: &str, lowered: &mut String) {
        let matches = self.matches(siblings, index, source, lowered);
        let node = &siblings[index];
        let shown = matches
            || self.kept.contains(&node.id)
                && view::has_row(siblings, index, source, self.comments_hidden);
        siblings[index].found = Found::new(matches, shown, &node.children);
    }

    /// Whether the row of `siblings[index]` has the text, or its **Trailing
    /// comment**, which has no row of its own.
    fn matches(&self, siblings: &[Node], index: usize, source: &str, lowered: &mut String) -> bool {
        if !view::has_row(siblings, index, source, self.comments_hidden) {
            return false;
        }
        self.found_in(&siblings[index], lowered)
            || edit::trailing_comment_of(siblings, index, source)
                .is_some_and(|comment| self.found_in(&siblings[comment], lowered))
    }

    fn found_in(&self, node: &Node, lowered: &mut String) -> bool {
        let whole = match &node.kind {
            NodeKind::Element {
                tag, attributes, ..
            } => attributes.is_empty().then_some(tag),
            NodeKind::Leaf(
                LeafKind::Text { content, .. }
                | LeafKind::Comment { content, .. }
                | LeafKind::Declaration { content, .. },
            ) => Some(content),
        };
        if let Some(text) = whole.filter(|text| text.len() <= SHORT && text.is_ascii()) {
            return short_contains(text, &self.lowered);
        }
        lowered.clear();
        row_parts(node, |part| lower(part, lowered));
        if lowered.len() <= SHORT {
            return short_contains(lowered, &self.lowered);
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

/// Whether a short `text`, in ASCII or lower case, has `part`, which is in
/// lower case. Does not study `part` first, as `str::contains` does: with
/// 300,000 short rows that takes longer than the search.
fn short_contains(text: &str, part: &str) -> bool {
    let is_part = |text: &[u8]| text.eq_ignore_ascii_case(part.as_bytes());
    text.len() >= part.len() && text.as_bytes().windows(part.len()).any(is_part)
}

/// What the row of `node` shows.
pub(crate) fn row_text(node: &Node) -> String {
    let mut text = String::new();
    row_parts(node, |part| text.push_str(part));
    text
}

/// The **Syntax colors** in the row of an Element.
pub(crate) fn row_colors(node: &Node) -> Vec<Colored> {
    let NodeKind::Element {
        tag, attributes, ..
    } = &node.kind
    else {
        return Vec::new();
    };
    // As `row_parts` puts them, but a value has its quotes.
    let attributes = attributes.iter().flat_map(|(name, value)| {
        [
            (" ", None),
            (name.as_str(), Some(ColorKind::Name)),
            ("=", Some(ColorKind::Mark)),
            ("\"", Some(ColorKind::Value)),
            (value.as_str(), Some(ColorKind::Value)),
            ("\"", Some(ColorKind::Value)),
        ]
    });
    colors::of_parts(std::iter::once((tag.as_str(), Some(ColorKind::Tag))).chain(attributes))
}

fn row_parts(node: &Node, mut out: impl FnMut(&str)) {
    match &node.kind {
        NodeKind::Element {
            tag, attributes, ..
        } => {
            out(tag);
            for (name, value) in attributes {
                for part in [" ", name, "=\"", value, "\""] {
                    out(part);
                }
            }
        }
        NodeKind::Leaf(
            LeafKind::Text { content, .. }
            | LeafKind::Comment { content, .. }
            | LeafKind::Declaration { content, .. },
        ) => out(content),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_text_is_searched_as_a_long_one() {
        let texts = ["", "a", "Book id=\"B1\"", "範例 İ ẞ K", "aabaab", "éÉ"];
        for text in texts {
            let mut lowered = String::new();
            lower(text, &mut lowered);
            for part in ["a", "aab", "b1", "例", "é", "k", "book id=\"b1\"", "ß", "i"] {
                assert_eq!(short_contains(&lowered, part), lowered.contains(part));
                if text.is_ascii() {
                    assert_eq!(short_contains(text, part), lowered.contains(part));
                }
            }
        }
    }
}
