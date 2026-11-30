//! O4 spike step 5: edit pipeline (partial reparse). Throwaway; see
//! docs/plan/2026-11-30-o4-spike.md.
//!
//! Three editing **Intent**s — rename an **Element**, edit an **Attribute**
//! value, insert a child — all reduce to the same mechanism: replace one byte
//! range of the source text, find the smallest enclosing `ELEMENT` (or the
//! `DOCUMENT` root, if the edit falls outside any element, e.g. in the
//! prolog), reparse only that node's own text, and splice the resulting
//! green subtree back into the full tree. `rowan::SyntaxNode::replace_with`
//! does the splice in time proportional to tree depth, not document size,
//! sharing every untouched sibling and ancestor structurally.

use crate::syntax_kind::SyntaxKind::{DOCUMENT, ELEMENT};
use crate::syntax_kind::SyntaxNode;
use crate::xml::{self, Mode};
use rowan::{NodeOrToken, TextRange, TextSize};
use std::ops::Range;

/// The smallest `ELEMENT` (or `DOCUMENT`, as a fallback) that fully contains
/// `range`. Which exact child a boundary-touching empty `range` resolves to
/// first does not matter: every candidate at a shared boundary has the same
/// `ELEMENT`/`DOCUMENT` ancestor.
pub fn target_for(root: &SyntaxNode, range: Range<usize>) -> SyntaxNode {
    let text_range = TextRange::new(
        TextSize::from(range.start as u32),
        TextSize::from(range.end as u32),
    );
    let covering = root.covering_element(text_range);
    let start = match covering {
        NodeOrToken::Node(n) => n,
        NodeOrToken::Token(t) => t.parent().expect("a token always has a parent"),
    };
    start
        .ancestors()
        .find(|n| matches!(n.kind(), ELEMENT | DOCUMENT))
        .expect("DOCUMENT is an ancestor of every node")
}

/// Replaces `full_src[edit.clone()]` with `replacement`, reparsing only the
/// smallest enclosing `ELEMENT`/`DOCUMENT` found by [`target_for`] and
/// splicing the result back into `root`. Returns the new full source text,
/// the new tree root, and the byte length of the text actually reparsed
/// (reported for locality, not itself an acceptance criterion).
pub fn reparse(
    mode: Mode,
    full_src: &str,
    root: &SyntaxNode,
    edit: Range<usize>,
    replacement: &str,
) -> (String, SyntaxNode, usize) {
    let target = target_for(root, edit.clone());
    let target_range = target.text_range();
    let target_start: usize = target_range.start().into();
    let target_end: usize = target_range.end().into();
    let target_src = &full_src[target_start..target_end];

    let local_start = edit.start - target_start;
    let local_end = edit.end - target_start;
    let new_target_src = format!(
        "{}{}{}",
        &target_src[..local_start],
        replacement,
        &target_src[local_end..]
    );

    let new_green = if target.kind() == DOCUMENT {
        xml::parse(&new_target_src, mode).green
    } else {
        xml::parse_element(&new_target_src, mode).green
    };
    let new_root_green = target.replace_with(new_green);

    let new_full_src = format!(
        "{}{}{}",
        &full_src[..target_start],
        new_target_src,
        &full_src[target_end..]
    );
    (
        new_full_src,
        SyntaxNode::new_root(new_root_green),
        target_src.len(),
    )
}
