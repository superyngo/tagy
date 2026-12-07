//! The Edit pipeline mechanism (§Edit pipeline): splices one or more byte-
//! range text replacements into a Session's source, reparses the whole
//! document, and projects it again — the same two steps `Session::load`
//! already does once. Returns the new `(text, nodes)` only if the result
//! parses and the caller's shape check passes; otherwise a [`Refusal`], and
//! the original Session (never seen by this module) is untouched.
//!
//! No **Intent**-specific knowledge lives here (§Testing Decisions: "a good
//! test drives the Session only") — each mutating **Intent** in `session.rs`
//! builds its own replacement(s) and shape check and calls [`apply`]. M2
//! always reparses the *whole* document rather than the spec's "smallest
//! enclosing Element" partial reparse — simpler, still correct, not yet
//! measured against the 50 ms Intent budget (see the M2 plan's "Open
//! questions").

use crate::syntax::xml;
use crate::tree::node::{LeafKind, Node, NodeId, NodeKind};
use crate::tree::project;
use std::ops::Range;

/// Why an edit was refused (§Edit pipeline: "refused with a reason"). One
/// reason string, not a typed enum of every failure mode — M2 has too few
/// distinct failure shapes to need one yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub message: String,
}

/// Splices `replacements` (byte range, replacement text) into `text` —
/// order doesn't matter, applied back-to-front so earlier ranges stay valid
/// — reparses the result, and projects it. `shape_check` inspects the new
/// Nodes and returns `Err` with a reason if the edit produced something the
/// caller's Intent does not accept.
pub(crate) fn apply(
    text: &str,
    mut replacements: Vec<(Range<usize>, String)>,
    shape_check: impl FnOnce(&[Node]) -> Result<(), String>,
) -> Result<(String, Vec<Node>), Refusal> {
    replacements.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut new_text = text.to_string();
    for (range, replacement) in &replacements {
        new_text.replace_range(range.clone(), replacement);
    }

    let result = xml::parse(&new_text);
    if let Some(err) = result.error {
        return Err(Refusal {
            message: format!("{} (at byte {})", err.message, err.pos),
        });
    }
    let root = xml::syntax_node(result.green);
    let (nodes, _next_id) = project::project(&root);
    shape_check(&nodes).map_err(|message| Refusal { message })?;
    Ok((new_text, nodes))
}

/// Walks `old` and `new` in lockstep and confirms every Node matches exactly
/// — same id, same order, same tag/Attributes/content — except `target`,
/// whose old/new `NodeKind` pair is handed to `allow` to approve or refuse.
/// Shared by every M2 Intent: each one only ever changes one Node's content,
/// never the tree's shape, so no Intent needs its own full-tree comparison.
pub(crate) fn assert_same_shape_except(
    old: &[Node],
    new: &[Node],
    target: NodeId,
    allow: &dyn Fn(&NodeKind, &NodeKind) -> Result<(), String>,
) -> Result<(), String> {
    if old.len() != new.len() {
        return Err("the edit changed the number of sibling Nodes".to_string());
    }
    for (o, n) in old.iter().zip(new.iter()) {
        if o.id != n.id {
            return Err("the edit changed Node order or identity".to_string());
        }
        if o.id == target {
            allow(&o.kind, &n.kind)?;
        } else {
            same_kind(&o.kind, &n.kind)?;
        }
        assert_same_shape_except(&o.children, &n.children, target, allow)?;
    }
    Ok(())
}

fn same_kind(old: &NodeKind, new: &NodeKind) -> Result<(), String> {
    match (old, new) {
        (
            NodeKind::Element {
                tag: ot,
                attributes: oa,
                ..
            },
            NodeKind::Element {
                tag: nt,
                attributes: na,
                ..
            },
        ) if ot == nt && oa == na => Ok(()),
        (NodeKind::Leaf(ol), NodeKind::Leaf(nl)) if leaf_content_eq(ol, nl) => Ok(()),
        _ => Err("the edit changed an untouched Node's tag, Attributes, or content".to_string()),
    }
}

fn leaf_content_eq(old: &LeafKind, new: &LeafKind) -> bool {
    match (old, new) {
        (
            LeafKind::Text {
                content: oc,
                cdata: ocd,
                ..
            },
            LeafKind::Text {
                content: nc,
                cdata: ncd,
                ..
            },
        ) => oc == nc && ocd == ncd,
        (LeafKind::Comment { content: oc, .. }, LeafKind::Comment { content: nc, .. }) => oc == nc,
        (
            LeafKind::Declaration {
                kind: ok,
                content: oc,
                ..
            },
            LeafKind::Declaration {
                kind: nk,
                content: nc,
                ..
            },
        ) => ok == nk && oc == nc,
        _ => false,
    }
}

/// Finds `id`'s path from the root Node list: the sequence of child
/// indices to follow — `path[..path.len() - 1]` reaches its parent's
/// children (empty for a top-level Node), `path[path.len() - 1]` is its own
/// index there. `None` if no Node has that id.
pub(crate) fn locate(nodes: &[Node], id: NodeId) -> Option<Vec<usize>> {
    for (i, n) in nodes.iter().enumerate() {
        if n.id == id {
            return Some(vec![i]);
        }
        if let Some(mut rest) = locate(&n.children, id) {
            let mut path = vec![i];
            path.append(&mut rest);
            return Some(path);
        }
    }
    None
}

/// Splices one replacement into `text`, reparses, and carries stable ids
/// across the edit (§Node identity: "an Intent never changes the ID of a
/// Node it did not create or delete") instead of `apply`'s shape-check-only
/// contract. `parent_path` locates the one parent whose children changed
/// (empty for the top-level list); `old_range` is the half-open range of
/// that parent's *old* children the edit replaced — empty for a pure
/// insert, non-empty for a pure delete. Used by `InsertNode`/`DeleteNode`,
/// the first Intents that change Node count (§Edit pipeline's "expected
/// tree" comparison and new-ID assignment, M4).
///
/// Nodes outside `old_range` keep their old id (their `kind`/`span` are
/// still taken from the fresh reparse, since content after the edit point
/// shifts even when it did not change) and are confirmed unchanged by
/// content along the way; Nodes inside it are the edit's actual result and
/// get ids freshly allocated from `next_id`, which only ever grows, never
/// reused (§Node identity).
pub(crate) fn apply_structural(
    text: &str,
    splice_range: Range<usize>,
    replacement: String,
    old_nodes: &[Node],
    parent_path: &[usize],
    old_range: Range<usize>,
    next_id: &mut u32,
) -> Result<(String, Vec<Node>), Refusal> {
    let mut new_text = text.to_string();
    new_text.replace_range(splice_range, &replacement);

    let result = xml::parse(&new_text);
    if let Some(err) = result.error {
        return Err(Refusal {
            message: format!("{} (at byte {})", err.message, err.pos),
        });
    }
    let root = xml::syntax_node(result.green);
    let (new_nodes, _next_id_hint) = project::project(&root);
    let nodes = structural_replace(old_nodes, &new_nodes, parent_path, old_range, next_id)
        .map_err(|message| Refusal { message })?;
    Ok((new_text, nodes))
}

/// Descends `parent_path` in lockstep through `old`/`new`, confirming every
/// sibling beside the path matches by content and carrying its old id, then
/// [`splice`]s the one list `old_range` names.
fn structural_replace(
    old: &[Node],
    new: &[Node],
    parent_path: &[usize],
    old_range: Range<usize>,
    next_id: &mut u32,
) -> Result<Vec<Node>, String> {
    let Some((&index, rest)) = parent_path.split_first() else {
        return splice(old, new, old_range, next_id);
    };
    if old.len() != new.len() {
        return Err(
            "the edit changed the number of sibling Nodes outside the edited point".to_string(),
        );
    }
    let mut result = Vec::with_capacity(old.len());
    for (i, (o, n)) in old.iter().zip(new.iter()).enumerate() {
        if i == index {
            same_kind(&o.kind, &n.kind)?;
            let children =
                structural_replace(&o.children, &n.children, rest, old_range.clone(), next_id)?;
            result.push(Node {
                id: o.id,
                kind: n.kind.clone(),
                children,
                span: n.span.clone(),
            });
        } else {
            result.push(carry_ids(o, n)?);
        }
    }
    Ok(result)
}

/// Replaces `old[old_range]` with whatever `new` has in its place: the
/// prefix and suffix around the range must still match `old` by content
/// (ids carried over); whatever lies between them in `new` — zero Nodes for
/// a delete, one or more for an insert — gets fresh ids, recursively.
///
/// A delete (`old_range` non-empty) whose immediate left and right
/// neighbors are both plain Text Nodes is a special case: removing
/// whatever separated two text runs joins them into one Text Node on
/// reparse — a direct, lossless consequence of the deletion, the same as
/// deleting a character between two words, not a shape mismatch (§Lossless
/// round trip). [`merge_boundary_text`] detects and carries it; nothing
/// else here needs to know about it.
fn splice(
    old: &[Node],
    new: &[Node],
    old_range: Range<usize>,
    next_id: &mut u32,
) -> Result<Vec<Node>, String> {
    if let Some(result) = merge_boundary_text(old, new, &old_range)? {
        return Ok(result);
    }

    let old_before = &old[..old_range.start];
    let old_after = &old[old_range.end..];
    let after_len = old_after.len();
    if new.len() < old_before.len() + after_len {
        return Err("the edit produced fewer Nodes than its untouched siblings alone".to_string());
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..new.len() - after_len];
    let new_after = &new[new.len() - after_len..];

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    for n in new_middle {
        result.push(assign_fresh_ids(n, next_id));
    }
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(result)
}

/// `old_range`'s immediate left (`old_before`'s last Node) and right
/// (`old_after`'s first Node) neighbors, if both are plain Text Nodes whose
/// concatenated content equals exactly one Text Node in `new` at that same
/// position — `old`/`new` otherwise lining up exactly everywhere else —
/// are the one merge [`splice`] accepts rather than refuses. Returns
/// `Ok(None)` when this shape doesn't apply (not a delete, no Text
/// neighbor on one side, or the lengths/content don't match exactly),
/// deferring to `splice`'s normal path.
fn merge_boundary_text(
    old: &[Node],
    new: &[Node],
    old_range: &Range<usize>,
) -> Result<Option<Vec<Node>>, String> {
    if old_range.is_empty() {
        return Ok(None);
    }
    let old_before = &old[..old_range.start];
    let old_after = &old[old_range.end..];
    let (Some(before_text), Some(after_text)) = (old_before.last(), old_after.first()) else {
        return Ok(None);
    };
    let (Some(before_content), Some(after_content)) = (
        plain_text_content(&before_text.kind),
        plain_text_content(&after_text.kind),
    ) else {
        return Ok(None);
    };
    let before_rest = &old_before[..old_before.len() - 1];
    let after_rest = &old_after[1..];
    if new.len() != before_rest.len() + 1 + after_rest.len() {
        return Ok(None);
    }
    let merged_index = before_rest.len();
    let merged = &new[merged_index];
    let Some(merged_content) = plain_text_content(&merged.kind) else {
        return Ok(None);
    };
    if merged_content != format!("{before_content}{after_content}") {
        return Ok(None);
    }

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in before_rest.iter().zip(new[..merged_index].iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.push(Node {
        id: before_text.id,
        kind: merged.kind.clone(),
        children: Vec::new(),
        span: merged.span.clone(),
    });
    for (o, n) in after_rest.iter().zip(new[merged_index + 1..].iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// A plain (non-CDATA) Text Node's content — CDATA keeps its own
/// `<![CDATA[`/`]]>` shell always, so it never merges with a neighbor.
fn plain_text_content(kind: &NodeKind) -> Option<&str> {
    match kind {
        NodeKind::Leaf(LeafKind::Text {
            cdata: false,
            content,
            ..
        }) => Some(content.as_str()),
        _ => None,
    }
}

/// Confirms `old` and `new` match by content — recursively, every
/// descendant too — and returns `new`'s kind/span (fresh, correct for the
/// post-edit text) with `old`'s id. A content mismatch, or a different
/// child count, anywhere in the subtree is a Refusal: the edit's effect
/// reached further than the one parent/range it claimed to touch (e.g. two
/// adjacent Text nodes merging into one across the edit point — see the M4
/// plan's "Open questions").
fn carry_ids(old: &Node, new: &Node) -> Result<Node, String> {
    same_kind(&old.kind, &new.kind)?;
    if old.children.len() != new.children.len() {
        return Err(
            "the edit changed the number of sibling Nodes outside the edited point".to_string(),
        );
    }
    let children = old
        .children
        .iter()
        .zip(new.children.iter())
        .map(|(o, n)| carry_ids(o, n))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Node {
        id: old.id,
        kind: new.kind.clone(),
        children,
        span: new.span.clone(),
    })
}

/// Assigns `n`, and every Node in its subtree, a never-before-used id from
/// `next_id` — the newly created side of an insert (§Node identity).
fn assign_fresh_ids(n: &Node, next_id: &mut u32) -> Node {
    let id = NodeId::new(*next_id);
    *next_id += 1;
    Node {
        id,
        kind: n.kind.clone(),
        children: n
            .children
            .iter()
            .map(|c| assign_fresh_ids(c, next_id))
            .collect(),
        span: n.span.clone(),
    }
}
