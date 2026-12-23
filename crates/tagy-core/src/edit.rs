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
/// — reparses the result, and projects it. A content edit never changes the
/// number of Nodes, so each new Node takes the id of the `old` one at its
/// place in document order (§Node identity) — refused when the count
/// differs. `shape_check` then inspects the new Nodes and returns `Err` with
/// a reason if the edit produced something the caller's Intent does not
/// accept.
pub(crate) fn apply(
    text: &str,
    old: &[Node],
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
    let (mut nodes, _next_id) = project::project(&root);
    if !assign_ids(&mut nodes, &document_order_ids(old)) {
        return Err(Refusal {
            message: "the edit changed the number of sibling Nodes".to_string(),
        });
    }
    shape_check(&nodes).map_err(|message| Refusal { message })?;
    Ok((new_text, nodes))
}

/// Every id in `nodes`, in document order.
pub(crate) fn document_order_ids(nodes: &[Node]) -> Vec<NodeId> {
    fn walk(nodes: &[Node], out: &mut Vec<NodeId>) {
        for node in nodes {
            out.push(node.id);
            walk(&node.children, out);
        }
    }
    let mut out = Vec::new();
    walk(nodes, &mut out);
    out
}

/// Gives freshly projected `nodes` the ids in `ids`, in document order.
/// `false` when the counts differ, leaving `nodes` half assigned.
pub(crate) fn assign_ids(nodes: &mut [Node], ids: &[NodeId]) -> bool {
    fn walk(nodes: &mut [Node], ids: &mut std::slice::Iter<NodeId>) -> bool {
        nodes.iter_mut().all(|node| {
            let Some(&id) = ids.next() else {
                return false;
            };
            node.id = id;
            walk(&mut node.children, ids)
        })
    }
    let mut ids = ids.iter();
    walk(nodes, &mut ids) && ids.next().is_none()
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
/// Five shapes are special-cased ahead of that default, each a Node
/// surviving in a different position (or under a different parent, or with
/// different content) rather than lining up position-for-position with its
/// old self:
/// - A delete (`old_range` non-empty) whose immediate left and right
///   neighbors are both plain Text Nodes merges them into one Text Node on
///   reparse — a direct, lossless consequence of the deletion, the same as
///   deleting a character between two words, not a shape mismatch
///   (§Lossless round trip). [`merge_boundary_text`] detects and carries
///   it.
/// - A delete (`old_range` ends with the target, or a leading-comment
///   stack swallowed ahead of it (§Extent's **leading comments**, M10), and
///   a hidden-whitespace sibling right after it) whose blank-line run gets
///   swallowed with it (§Extent's **Trailing blank lines**, M9) leaves that
///   sibling in place, shortened — [`blank_trim_shape`] detects and carries
///   its id forward.
/// - A Wrap (`old_range` is one Node, replaced by one Element wrapping a
///   matching child) or an Unwrap (`old_range` is one Element, replaced by
///   its own children) carries the surviving Node(s)' ids across the shape
///   change. [`wrap_unwrap_boundary`] detects and carries it (M5).
/// - A Move (`old_range` is two or more Nodes — the moved Node, its swap
///   partner, and anything skipped between them) whose two endpoints swap
///   content while everything between them stays the same, same order —
///   [`move_shape`] carries every one of their ids onto its new position
///   (M7). `mv`'s own M14 extension widens `old_range` to include `hi`'s
///   (the swap's larger-index endpoint's) own trailing hidden-whitespace
///   sibling too, carrying its own blank-line run along with it instead of
///   stranding it with `lo` — [`move_trailing_blank_shape`] detects and
///   carries it (§Extent's **Trailing blank lines**, M14). `mv`'s own M15
///   extension
///   further widens `old_range`'s start backward past `lo`'s own
///   leading-comment chain, and its matching ahead past `hi`'s own, so
///   both endpoints bring their own chain along too —
///   [`move_leading_comments_shape`] detects and carries it (§Extent's
///   **leading comments**, M15). `mv`'s own M20 extension further widens
///   `old_range`'s matching ahead past `hi`'s own single Trailing
///   comment too (chained ahead of M14's own widening), and includes
///   `lo`'s own, already inside `old_range`, so both endpoints bring
///   their own Trailing comment along too —
///   [`move_trailing_comments_shape`] detects and carries it (§Extent's
///   **Trailing comment**, M20).
fn splice(
    old: &[Node],
    new: &[Node],
    old_range: Range<usize>,
    next_id: &mut u32,
) -> Result<Vec<Node>, String> {
    if let Some(result) = merge_boundary_text(old, new, &old_range)? {
        return Ok(result);
    }
    if let Some(result) = blank_trim_shape(old, new, &old_range)? {
        return Ok(result);
    }
    if let Some(result) = wrap_unwrap_boundary(old, new, &old_range, next_id)? {
        return Ok(result);
    }
    if let Some(result) = move_leading_comments_shape(
        &old[..old_range.start],
        &old[old_range.clone()],
        &old[old_range.end..],
        new,
        next_id,
    )? {
        return Ok(result);
    }
    if let Some(result) = move_trailing_comments_shape(
        &old[..old_range.start],
        &old[old_range.clone()],
        &old[old_range.end..],
        new,
        next_id,
    )? {
        return Ok(result);
    }
    if let Some(result) = move_trailing_blank_shape(
        &old[..old_range.start],
        &old[old_range.clone()],
        &old[old_range.end..],
        new,
        next_id,
    )? {
        return Ok(result);
    }
    if let Some(result) = move_shape(
        &old[..old_range.start],
        &old[old_range.clone()],
        &old[old_range.end..],
        new,
    )? {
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

/// Move shape: `old_middle` (`old_range`'s two or more Nodes) is the moved
/// Node, its swap partner, and anything skipped between them (§Move, M7) —
/// matches when `new`'s replacement at that position has the same count,
/// its first Node matches `old_middle`'s last one by content (`carry_ids`)
/// and its last Node matches `old_middle`'s first one, with everything
/// strictly between matching `old_middle`'s own middle, same order —
/// carrying every one of those ids onto its new position instead of
/// `splice`'s default "assign everything in `old_range` a fresh id".
/// Returns `Ok(None)` when `old_middle` has fewer than two Nodes, the
/// count doesn't line up, or the content doesn't match this shape
/// (deferring to `splice`'s normal path).
fn move_shape(
    old_before: &[Node],
    old_middle: &[Node],
    old_after: &[Node],
    new: &[Node],
) -> Result<Option<Vec<Node>>, String> {
    if old_middle.len() < 2 {
        return Ok(None);
    }
    let after_len = old_after.len();
    if new.len() != old_before.len() + old_middle.len() + after_len {
        return Ok(None);
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..new.len() - after_len];
    let new_after = &new[new.len() - after_len..];

    let Ok(first) = carry_ids(
        old_middle.last().expect("len >= 2 checked above"),
        &new_middle[0],
    ) else {
        return Ok(None);
    };
    let Ok(last) = carry_ids(
        &old_middle[0],
        new_middle.last().expect("len >= 2 checked above"),
    ) else {
        return Ok(None);
    };
    let mut middle = Vec::with_capacity(new_middle.len());
    middle.push(first);
    for (o, n) in old_middle[1..old_middle.len() - 1]
        .iter()
        .zip(new_middle[1..new_middle.len() - 1].iter())
    {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }
    middle.push(last);

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.extend(middle);
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// Move-with-Trailing-blank shape (M14): like [`move_shape`], but
/// `old_middle`'s own structure, before the swap, is `[lo's own core, 0 or
/// 1 untouched separator Nodes, hi's own core, hi's own trailing
/// hidden-whitespace sibling]` — `mv`'s own M14 extension widens
/// `old_range` to include that last Node (via `widen_for_trailing_blank`,
/// M9/M12) so `hi`'s own blank-line run travels with it instead of being
/// stranded with `lo` after the swap (see the M14 plan, "Why only one side
/// needs widening" — `lo`'s own side, facing the untouched separator,
/// never needs this; it already travels correctly inside `move_shape`'s
/// own preserved middle). After the swap: `hi`'s own core first, then its
/// own captured blank-line run — merged into the untouched separator's own
/// Node when one exists (two adjacent plain Text spans cannot survive
/// reparse apart; the *untouched* separator's own old id wins, the same
/// "surviving neighbor" convention [`blank_trim_shape`] established, M9),
/// or standing alone with a fresh id when there is no separator to merge
/// into — then `lo`'s own core, then whatever `trailing_blank_run_len`
/// left behind of `hi`'s own former trailing sibling (carrying *that*
/// Node's own old id, same "surviving sibling" convention). Returns
/// `Ok(None)` when `old_middle` is too short, its last Node isn't a
/// genuine widened trailing-blank sibling, there is more than one
/// untouched separator Node (not expected — adjacent plain Text already
/// merges at parse time), or the content doesn't line up this way
/// (deferring to `move_shape`'s own plain-swap path).
fn move_trailing_blank_shape(
    old_before: &[Node],
    old_middle: &[Node],
    old_after: &[Node],
    new: &[Node],
    next_id: &mut u32,
) -> Result<Option<Vec<Node>>, String> {
    if old_middle.len() < 3 {
        return Ok(None);
    }
    let hi_ws = old_middle.last().expect("len >= 3 checked above");
    if !is_hidden_whitespace(hi_ws) {
        return Ok(None);
    }
    let hi_ws_content =
        plain_text_content(&hi_ws.kind).expect("is_hidden_whitespace implies plain Text");
    let run_len = trailing_blank_run_len(hi_ws_content);
    if run_len == 0 {
        return Ok(None);
    }
    let captured = &hi_ws_content[..run_len];
    let remainder = &hi_ws_content[run_len..];

    let hi_core = &old_middle[old_middle.len() - 2];
    let lo_core = &old_middle[0];
    let separators = &old_middle[1..old_middle.len() - 2];
    if separators.len() > 1 || separators.first().is_some_and(|s| !is_hidden_whitespace(s)) {
        return Ok(None);
    }

    let after_len = old_after.len();
    let new_middle_len = old_middle.len() + usize::from(separators.is_empty());
    if new.len() != old_before.len() + new_middle_len + after_len {
        return Ok(None);
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
    let new_after = &new[new.len() - after_len..];

    let Ok(hi_carried) = carry_ids(hi_core, &new_middle[0]) else {
        return Ok(None);
    };

    let (captured_node, next_index) = match separators.first() {
        Some(sep) => {
            let sep_content =
                plain_text_content(&sep.kind).expect("checked is_hidden_whitespace above");
            let expected = format!("{captured}{sep_content}");
            let Some(merged_content) = plain_text_content(&new_middle[1].kind) else {
                return Ok(None);
            };
            if merged_content != expected {
                return Ok(None);
            }
            (
                Node {
                    id: sep.id,
                    kind: new_middle[1].kind.clone(),
                    children: Vec::new(),
                    span: new_middle[1].span.clone(),
                },
                2,
            )
        }
        None => {
            let Some(standalone_content) = plain_text_content(&new_middle[1].kind) else {
                return Ok(None);
            };
            if standalone_content != captured {
                return Ok(None);
            }
            (assign_fresh_ids(&new_middle[1], next_id), 2)
        }
    };

    let Ok(lo_carried) = carry_ids(lo_core, &new_middle[next_index]) else {
        return Ok(None);
    };

    let Some(remainder_content) = plain_text_content(&new_middle[next_index + 1].kind) else {
        return Ok(None);
    };
    if remainder_content != remainder {
        return Ok(None);
    }
    let remainder_node = Node {
        id: hi_ws.id,
        kind: new_middle[next_index + 1].kind.clone(),
        children: Vec::new(),
        span: new_middle[next_index + 1].span.clone(),
    };

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.push(hi_carried);
    result.push(captured_node);
    result.push(lo_carried);
    result.push(remainder_node);
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// Length of a leading-comment chain stacked at the very front of
/// `nodes` — forward mirror of [`widen_for_leading_comments`]'s own
/// attachment rule, reading each Node's own content directly (no `text`
/// parameter needed, unlike the splice-time check `mv` runs before
/// building its replacement) — used by [`move_leading_comments_shape`]'s
/// own independent re-derivation of `old_middle`'s shape (§Extent's
/// **leading comments**, M10/M15). Returns 0 when `nodes` doesn't start
/// with one.
fn leading_group_len(nodes: &[Node]) -> usize {
    let mut i = 0;
    while i + 1 < nodes.len() && is_comment(&nodes[i]) {
        let separator = &nodes[i + 1];
        let attached = is_hidden_whitespace(separator)
            && plain_text_content(&separator.kind).is_some_and(|c| trailing_blank_run_len(c) == 0);
        if !attached {
            break;
        }
        i += 2;
    }
    i
}

/// Backward mirror of [`leading_group_len`]: how far a leading-comment
/// chain stacked directly before `nodes[core_index]` extends — `0` when
/// there is nothing to sweep.
fn trailing_group_len(nodes: &[Node], core_index: usize) -> usize {
    let mut start = core_index;
    while start >= 2 {
        let separator = &nodes[start - 1];
        let comment = &nodes[start - 2];
        let attached = is_comment(comment)
            && is_hidden_whitespace(separator)
            && plain_text_content(&separator.kind).is_some_and(|c| trailing_blank_run_len(c) == 0);
        if !attached {
            break;
        }
        start -= 2;
    }
    core_index - start
}

/// Move-with-leading-comments shape (M15): like [`move_shape`]/
/// [`move_trailing_blank_shape`], but `old_middle` carries `lo`'s own
/// leading-comment chain at its very front and/or `hi`'s own
/// leading-comment chain stacked directly against `hi`'s own core (with
/// `hi`'s own trailing blank-line run, M14, still immediately after `hi`'s
/// core when present) — `mv`'s own M15 extension widens `old_range`'s
/// start backward past `lo`'s own chain, and its matching ahead past
/// `hi`'s own chain too (§Extent's **leading comments**, M10). Detects
/// both groups structurally (independently of whatever `mv` itself
/// computed, the same "re-derive from content" discipline every other
/// shape here follows), then carries each group's own ids onto `new`'s
/// reordered front (`hi`'s group first) and back (`lo`'s group last)
/// position-for-position — every comment (and its own separator) keeps
/// its own old id, never a fresh one (§Node identity) — reusing
/// `move_trailing_blank_shape`'s own "merge into the surviving separator,
/// or stand alone" rule for `hi`'s own trailing-blank run when present.
/// Returns `Ok(None)` when neither endpoint actually has its own chain
/// (deferring to `move_trailing_blank_shape`'s/`move_shape`'s own
/// plain-swap path), `old_middle` is too short, or the content doesn't
/// line up this way — including the one combination this plan leaves a
/// Refusal rather than a handled case: `hi`'s own trailing-blank run with
/// nothing left between the two groups once widened, merging directly
/// into `lo`'s own core content instead of a dedicated separator Node (see
/// the M15 plan's "Interaction with M14").
fn move_leading_comments_shape(
    old_before: &[Node],
    old_middle: &[Node],
    old_after: &[Node],
    new: &[Node],
    next_id: &mut u32,
) -> Result<Option<Vec<Node>>, String> {
    if old_middle.len() < 2 {
        return Ok(None);
    }
    let lo_chain_len = leading_group_len(old_middle);
    if lo_chain_len >= old_middle.len() {
        return Ok(None);
    }
    let lo_core_index = lo_chain_len;

    let last = old_middle.last().expect("len >= 2 checked above");
    let tail_present = old_middle.len() > lo_core_index + 1
        && is_hidden_whitespace(last)
        && plain_text_content(&last.kind).is_some_and(|c| trailing_blank_run_len(c) > 0);
    let hi_core_index = old_middle.len() - 1 - usize::from(tail_present);
    if hi_core_index <= lo_core_index {
        return Ok(None);
    }
    let hi_chain_start = hi_core_index - trailing_group_len(old_middle, hi_core_index);
    if hi_chain_start <= lo_core_index {
        return Ok(None);
    }
    if lo_chain_len == 0 && hi_chain_start == hi_core_index {
        return Ok(None); // neither side has its own chain: defer to the plain shapes
    }

    let lo_group = &old_middle[..=lo_core_index];
    let true_middle = &old_middle[lo_core_index + 1..hi_chain_start];
    let hi_group = &old_middle[hi_chain_start..=hi_core_index];
    if true_middle.len() > 1
        || true_middle
            .first()
            .is_some_and(|s| !is_hidden_whitespace(s))
    {
        return Ok(None); // never happens: adjacent plain Text already merges at parse time
    }

    let after_len = old_after.len();

    if !tail_present {
        let new_middle_len = hi_group.len() + true_middle.len() + lo_group.len();
        if new.len() != old_before.len() + new_middle_len + after_len {
            return Ok(None);
        }
        let new_before = &new[..old_before.len()];
        let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
        let new_after = &new[new.len() - after_len..];

        let mut middle = Vec::with_capacity(new_middle_len);
        for (o, n) in hi_group
            .iter()
            .chain(true_middle.iter())
            .chain(lo_group.iter())
            .zip(new_middle.iter())
        {
            let Ok(carried) = carry_ids(o, n) else {
                return Ok(None);
            };
            middle.push(carried);
        }

        let mut result = Vec::with_capacity(new.len());
        for (o, n) in old_before.iter().zip(new_before.iter()) {
            result.push(carry_ids(o, n)?);
        }
        result.extend(middle);
        for (o, n) in old_after.iter().zip(new_after.iter()) {
            result.push(carry_ids(o, n)?);
        }
        return Ok(Some(result));
    }

    // `hi`'s own trailing blank-line run (M14) travels with it too.
    let hi_ws = last;
    let hi_ws_content = plain_text_content(&hi_ws.kind).expect("checked by tail_present");
    let run_len = trailing_blank_run_len(hi_ws_content);
    let captured = &hi_ws_content[..run_len];
    let remainder = &hi_ws_content[run_len..];

    let new_middle_len = hi_group.len() + 1 + lo_group.len() + 1;
    if new.len() != old_before.len() + new_middle_len + after_len {
        return Ok(None);
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
    let new_after = &new[new.len() - after_len..];

    let mut middle = Vec::with_capacity(new_middle_len);
    for (o, n) in hi_group.iter().zip(new_middle[..hi_group.len()].iter()) {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }

    let (captured_node, next_index) = match true_middle.first() {
        Some(sep) => {
            let sep_content =
                plain_text_content(&sep.kind).expect("checked is_hidden_whitespace above");
            let expected = format!("{captured}{sep_content}");
            let Some(merged_content) = plain_text_content(&new_middle[hi_group.len()].kind) else {
                return Ok(None);
            };
            if merged_content != expected {
                return Ok(None);
            }
            (
                Node {
                    id: sep.id,
                    kind: new_middle[hi_group.len()].kind.clone(),
                    children: Vec::new(),
                    span: new_middle[hi_group.len()].span.clone(),
                },
                hi_group.len() + 1,
            )
        }
        None => {
            let Some(standalone_content) = plain_text_content(&new_middle[hi_group.len()].kind)
            else {
                return Ok(None);
            };
            if standalone_content != captured {
                return Ok(None);
            }
            (
                assign_fresh_ids(&new_middle[hi_group.len()], next_id),
                hi_group.len() + 1,
            )
        }
    };
    middle.push(captured_node);

    for (o, n) in lo_group
        .iter()
        .zip(new_middle[next_index..next_index + lo_group.len()].iter())
    {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }

    let remainder_index = next_index + lo_group.len();
    let Some(remainder_content) = plain_text_content(&new_middle[remainder_index].kind) else {
        return Ok(None);
    };
    if remainder_content != remainder {
        return Ok(None);
    }
    middle.push(Node {
        id: hi_ws.id,
        kind: new_middle[remainder_index].kind.clone(),
        children: Vec::new(),
        span: new_middle[remainder_index].span.clone(),
    });

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.extend(middle);
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// Does `nodes[index]` have its own single **Trailing comment** (§Extent,
/// story 29) directly after it — span adjacency alone, no `text` needed,
/// the same "re-derive from content" discipline [`leading_group_len`]
/// already uses. Unlike leading comments (M10), never a stack —
/// [`widen_for_trailing_comment`] only ever swallows one.
fn has_own_trailing_comment(nodes: &[Node], index: usize) -> bool {
    match nodes.get(index + 1) {
        Some(comment) => is_comment(comment) && comment.span.start == nodes[index].span.end,
        None => false,
    }
}

/// Move-with-Trailing-comment shape (M20): like
/// [`move_trailing_blank_shape`], but `lo`'s and/or `hi`'s own core may be
/// directly followed by its own single Trailing comment (§Extent, story
/// 29) before `hi`'s own trailing blank-line run (M14), if any. Detects
/// both possible comments structurally, then carries each one's own old
/// id along with the core Node it is attached to, reusing
/// `move_trailing_blank_shape`'s own "merge into the surviving separator,
/// or stand alone" rule for `hi`'s own trailing blank-line run when
/// present. Returns `Ok(None)` when neither endpoint has its own Trailing
/// comment (deferring to `move_trailing_blank_shape`'s/`move_shape`'s own
/// plain-swap path), `old_middle` is too short, `lo` or `hi` also has its
/// own leading-comment chain (M15) — that composition stays a Refusal,
/// not a handled case, see the M20 plan's "Interaction with M14/M15" —
/// or the content doesn't line up this way.
fn move_trailing_comments_shape(
    old_before: &[Node],
    old_middle: &[Node],
    old_after: &[Node],
    new: &[Node],
    next_id: &mut u32,
) -> Result<Option<Vec<Node>>, String> {
    if old_middle.len() < 2 || leading_group_len(old_middle) > 0 {
        return Ok(None);
    }
    let lo_has_comment = has_own_trailing_comment(old_middle, 0);
    let lo_group_len = 1 + usize::from(lo_has_comment);
    if lo_group_len >= old_middle.len() {
        return Ok(None);
    }

    let last = old_middle.last().expect("len >= 2 checked above");
    let tail_present = old_middle.len() > lo_group_len + 1
        && is_hidden_whitespace(last)
        && plain_text_content(&last.kind).is_some_and(|c| trailing_blank_run_len(c) > 0);
    let end_index = old_middle.len() - 1 - usize::from(tail_present);
    if end_index < lo_group_len {
        return Ok(None);
    }
    let hi_has_comment =
        end_index > lo_group_len && has_own_trailing_comment(old_middle, end_index - 1);
    let hi_core_index = end_index - usize::from(hi_has_comment);
    if hi_core_index < lo_group_len || trailing_group_len(old_middle, hi_core_index) > 0 {
        return Ok(None);
    }
    if !lo_has_comment && !hi_has_comment {
        return Ok(None); // neither side has its own Trailing comment
    }
    let hi_group_len = 1 + usize::from(hi_has_comment);

    let lo_group = &old_middle[..lo_group_len];
    let true_middle = &old_middle[lo_group_len..hi_core_index];
    let hi_group = &old_middle[hi_core_index..hi_core_index + hi_group_len];
    if true_middle.len() > 1
        || true_middle
            .first()
            .is_some_and(|s| !is_hidden_whitespace(s))
    {
        return Ok(None); // never happens: adjacent plain Text already merges at parse time
    }

    let after_len = old_after.len();

    if !tail_present {
        let new_middle_len = hi_group.len() + true_middle.len() + lo_group.len();
        if new.len() != old_before.len() + new_middle_len + after_len {
            return Ok(None);
        }
        let new_before = &new[..old_before.len()];
        let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
        let new_after = &new[new.len() - after_len..];

        let mut middle = Vec::with_capacity(new_middle_len);
        for (o, n) in hi_group
            .iter()
            .chain(true_middle.iter())
            .chain(lo_group.iter())
            .zip(new_middle.iter())
        {
            let Ok(carried) = carry_ids(o, n) else {
                return Ok(None);
            };
            middle.push(carried);
        }

        let mut result = Vec::with_capacity(new.len());
        for (o, n) in old_before.iter().zip(new_before.iter()) {
            result.push(carry_ids(o, n)?);
        }
        result.extend(middle);
        for (o, n) in old_after.iter().zip(new_after.iter()) {
            result.push(carry_ids(o, n)?);
        }
        return Ok(Some(result));
    }

    // `hi`'s own trailing blank-line run (M14) travels with it too.
    let hi_ws = last;
    let hi_ws_content = plain_text_content(&hi_ws.kind).expect("checked by tail_present");
    let run_len = trailing_blank_run_len(hi_ws_content);
    let captured = &hi_ws_content[..run_len];
    let remainder = &hi_ws_content[run_len..];

    let new_middle_len = hi_group.len() + 1 + lo_group.len() + 1;
    if new.len() != old_before.len() + new_middle_len + after_len {
        return Ok(None);
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
    let new_after = &new[new.len() - after_len..];

    let mut middle = Vec::with_capacity(new_middle_len);
    for (o, n) in hi_group.iter().zip(new_middle[..hi_group.len()].iter()) {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }

    let (captured_node, next_index) = match true_middle.first() {
        Some(sep) => {
            let sep_content =
                plain_text_content(&sep.kind).expect("checked is_hidden_whitespace above");
            let expected = format!("{captured}{sep_content}");
            let Some(merged_content) = plain_text_content(&new_middle[hi_group.len()].kind) else {
                return Ok(None);
            };
            if merged_content != expected {
                return Ok(None);
            }
            (
                Node {
                    id: sep.id,
                    kind: new_middle[hi_group.len()].kind.clone(),
                    children: Vec::new(),
                    span: new_middle[hi_group.len()].span.clone(),
                },
                hi_group.len() + 1,
            )
        }
        None => {
            let Some(standalone_content) = plain_text_content(&new_middle[hi_group.len()].kind)
            else {
                return Ok(None);
            };
            if standalone_content != captured {
                return Ok(None);
            }
            (
                assign_fresh_ids(&new_middle[hi_group.len()], next_id),
                hi_group.len() + 1,
            )
        }
    };
    middle.push(captured_node);

    for (o, n) in lo_group
        .iter()
        .zip(new_middle[next_index..next_index + lo_group.len()].iter())
    {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }

    let remainder_index = next_index + lo_group.len();
    let Some(remainder_content) = plain_text_content(&new_middle[remainder_index].kind) else {
        return Ok(None);
    };
    if remainder_content != remainder {
        return Ok(None);
    }
    middle.push(Node {
        id: hi_ws.id,
        kind: new_middle[remainder_index].kind.clone(),
        children: Vec::new(),
        span: new_middle[remainder_index].span.clone(),
    });

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.extend(middle);
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// `old_range`'s one Node (`target`), if `new`'s replacement in its place
/// is a Wrap or an Unwrap of it — the shapes [`splice`] carries ids through
/// rather than reassigning fresh ones (M5). Returns `Ok(None)` when neither
/// shape applies (wrong range length, or the content doesn't match),
/// deferring to `splice`'s normal path.
fn wrap_unwrap_boundary(
    old: &[Node],
    new: &[Node],
    old_range: &Range<usize>,
    next_id: &mut u32,
) -> Result<Option<Vec<Node>>, String> {
    if old_range.len() != 1 {
        return Ok(None);
    }
    let old_before = &old[..old_range.start];
    let old_after = &old[old_range.end..];
    let target = &old[old_range.start];

    if let Some(result) = wrap_shape(old_before, target, old_after, new, next_id)? {
        return Ok(Some(result));
    }
    unwrap_shape(old_before, target, old_after, new)
}

/// Wrap shape: `new`'s replacement for `target` is exactly one Element
/// with exactly one child matching `target` by content (`carry_ids`) —
/// the child carries `target`'s id, the wrapper Element gets a fresh one
/// from `next_id`. A Wrap never changes what is adjacent to `target`, so
/// `old_before`/`old_after` line up with `new` position-for-position, same
/// as `splice`'s default path.
fn wrap_shape(
    old_before: &[Node],
    target: &Node,
    old_after: &[Node],
    new: &[Node],
    next_id: &mut u32,
) -> Result<Option<Vec<Node>>, String> {
    let after_len = old_after.len();
    if new.len() < old_before.len() + after_len {
        return Ok(None);
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..new.len() - after_len];
    let new_after = &new[new.len() - after_len..];

    let [wrapper] = new_middle else {
        return Ok(None);
    };
    if !matches!(wrapper.kind, NodeKind::Element { .. }) {
        return Ok(None);
    }
    let [wrapper_child] = wrapper.children.as_slice() else {
        return Ok(None);
    };
    let Ok(carried_child) = carry_ids(target, wrapper_child) else {
        return Ok(None);
    };
    let id = NodeId::new(*next_id);
    *next_id += 1;
    let middle = Node {
        id,
        kind: wrapper.kind.clone(),
        children: vec![carried_child],
        span: wrapper.span.clone(),
    };

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.push(middle);
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// Unwrap shape: `target` is an Element replaced in place by its own
/// `children`. Hoisting those children can put a new pair of Nodes next to
/// each other that were never adjacent before: `target`'s first child next
/// to `old_before`'s last Node, and/or `target`'s last child next to
/// `old_after`'s first Node. Where that newly-adjacent pair are both plain
/// Text, they merge into one Text Node on reparse — the same rule
/// `merge_boundary_text` applies to a plain delete, just at up to two
/// seams instead of one, and (when `target` has exactly one plain-Text
/// child merging on both sides at once) all three merging into one. Every
/// other adjacent pair in `old_before`/`target.children`/`old_after` was
/// already a valid parse before this edit, so it never merges here.
///
/// Each merged Node carries its left-most contributor's id, same
/// convention as `merge_boundary_text`; a Node that doesn't merge carries
/// its own id via `carry_ids`, falling back to `Ok(None)` the same way
/// `wrap_shape` does when it doesn't actually match `target`'s content —
/// this is what lets a same-count, different-shape replacement (e.g. a
/// single-target `Remark`, M6) fall through to `splice`'s normal path
/// instead of a spurious `Err`. Returns `Ok(None)` when `target` isn't an
/// Element or the content doesn't line up this way (deferring to
/// `splice`'s normal path).
fn unwrap_shape(
    old_before: &[Node],
    target: &Node,
    old_after: &[Node],
    new: &[Node],
) -> Result<Option<Vec<Node>>, String> {
    if !matches!(target.kind, NodeKind::Element { .. }) {
        return Ok(None);
    }
    let logical: Vec<&Node> = old_before
        .iter()
        .chain(target.children.iter())
        .chain(old_after.iter())
        .collect();
    let n_before = old_before.len();
    let n_children = target.children.len();
    let seam_a = n_before > 0 && n_children > 0;
    let seam_b = n_children > 0 && !old_after.is_empty();
    let mergeable = |i: usize| {
        let at_seam = (seam_a && i + 1 == n_before) || (seam_b && i + 1 == n_before + n_children);
        at_seam
            && plain_text_content(&logical[i].kind).is_some()
            && plain_text_content(&logical[i + 1].kind).is_some()
    };

    let mut groups: Vec<Vec<&Node>> = Vec::new();
    for (i, node) in logical.iter().enumerate() {
        if i > 0 && mergeable(i - 1) {
            groups.last_mut().expect("pushed below").push(node);
        } else {
            groups.push(vec![node]);
        }
    }
    if new.len() != groups.len() {
        return Ok(None);
    }

    let mut result = Vec::with_capacity(new.len());
    for (group, n) in groups.iter().zip(new.iter()) {
        if let [single] = group.as_slice() {
            let Ok(carried) = carry_ids(single, n) else {
                return Ok(None);
            };
            result.push(carried);
            continue;
        }
        let Some(merged_content) = plain_text_content(&n.kind) else {
            return Ok(None);
        };
        let expected: String = group
            .iter()
            .map(|g| plain_text_content(&g.kind).unwrap_or_default())
            .collect();
        if merged_content != expected {
            return Ok(None);
        }
        result.push(Node {
            id: group[0].id,
            kind: n.kind.clone(),
            children: Vec::new(),
            span: n.span.clone(),
        });
    }
    Ok(Some(result))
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

/// `old_range` ends with a hidden-whitespace sibling right after the
/// deleted content ([`is_hidden_whitespace`]) whose own blank-line run
/// ([`trailing_blank_run_len`]) is nonzero. What `old_range` covers
/// *before* that last Node never matters here — only it and whatever sits
/// immediately outside `old_range` decide the result, the same as
/// [`merge_boundary_text`] — so this also covers a delete that swallows one
/// or more leading comments ahead of the target too (§Extent's **leading
/// comments**, M10), with no change below. Matches when `new`'s
/// replacement at that position is exactly one plain Text Node whose
/// content is that sibling's content with the run removed from the front —
/// or, when `old_range`'s *other* neighbor (`old_before`'s last Node,
/// outside `old_range`, same as `merge_boundary_text` looks at) is also
/// plain Text, that neighbor's own content plus the trimmed remainder, the
/// two having merged on reparse because nothing is left standing between
/// them (the same boundary effect `merge_boundary_text` carries for a
/// plain delete). Carries the surviving plain-text neighbor's own old id
/// forward — the left one when it merged in, otherwise the trimmed
/// sibling's own (nothing new is stored, nothing new is created either —
/// §Extent's **Trailing blank lines**, M9). Returns `Ok(None)` when this
/// shape doesn't apply (`old_range` too short, no blank-line run to
/// swallow, or the lengths/content don't match exactly), deferring to
/// `splice`'s normal path.
fn blank_trim_shape(
    old: &[Node],
    new: &[Node],
    old_range: &Range<usize>,
) -> Result<Option<Vec<Node>>, String> {
    if old_range.len() < 2 {
        return Ok(None);
    }
    let ws = &old[old_range.end - 1];
    if !is_hidden_whitespace(ws) {
        return Ok(None);
    }
    let ws_content = plain_text_content(&ws.kind).expect("is_hidden_whitespace implies plain Text");
    let run_len = trailing_blank_run_len(ws_content);
    if run_len == 0 {
        return Ok(None);
    }
    let kept = &ws_content[run_len..];

    let old_before = &old[..old_range.start];
    let old_after = &old[old_range.end..];
    let left = old_before
        .last()
        .and_then(|n| plain_text_content(&n.kind).map(|c| (n, c)));
    let before_rest = &old_before[..old_before.len() - left.map_or(0, |_| 1)];
    let (expected, surviving_id) = match left {
        Some((left_node, left_content)) => (format!("{left_content}{kept}"), left_node.id),
        None => (kept.to_string(), ws.id),
    };

    if new.len() != before_rest.len() + 1 + old_after.len() {
        return Ok(None);
    }
    let trimmed_index = before_rest.len();
    let trimmed = &new[trimmed_index];
    let Some(trimmed_content) = plain_text_content(&trimmed.kind) else {
        return Ok(None);
    };
    if trimmed_content != expected {
        return Ok(None);
    }

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in before_rest.iter().zip(new[..trimmed_index].iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.push(Node {
        id: surviving_id,
        kind: trimmed.kind.clone(),
        children: Vec::new(),
        span: trimmed.span.clone(),
    });
    for (o, n) in old_after.iter().zip(new[trimmed_index + 1..].iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// Byte length, from the start of a hidden-whitespace Node's own content,
/// of the blank-line run to swallow (§Extent's **Trailing blank lines**,
/// M9) — 0 when fewer than two line breaks exist (no blank line, the
/// ordinary one-line separator case M4's `merge_boundary_text` already
/// covers). Otherwise the offset just before the *last* line break — so
/// the final line (the indentation leading into whatever comes next, or a
/// parent's close tag) always survives untouched, CRLF kept whole.
pub(crate) fn trailing_blank_run_len(ws_content: &str) -> usize {
    if ws_content.matches('\n').count() < 2 {
        return 0;
    }
    let last_nl = ws_content.rfind('\n').expect("checked above: at least two");
    if last_nl > 0 && ws_content.as_bytes()[last_nl - 1] == b'\r' {
        last_nl - 1
    } else {
        last_nl
    }
}

/// Widens a removal's own end to swallow the target's own trailing
/// blank-line run too, when the sibling right after it (`siblings[index +
/// 1]`) is hidden whitespace with one (§Extent's **Trailing blank
/// lines**, M9) — shared by `delete_node` (M9, which also sweeps leading
/// comments ahead of this, M10) and `MoveTo`'s own removal step (which
/// sweeps leading comments too, via [`widen_for_leading_comments`], M13).
/// Returns the widened span end and the one-past-last sibling index the
/// widened removal now covers — `index + 1` when there is no run to
/// swallow, matching `blank_trim_shape`'s own range-length guard either
/// way.
pub(crate) fn widen_for_trailing_blank(
    siblings: &[Node],
    text: &str,
    index: usize,
    span_end: usize,
) -> (usize, usize) {
    match siblings.get(index + 1) {
        Some(ws) if is_hidden_whitespace(ws) => {
            let run_len = trailing_blank_run_len(&text[ws.span.clone()]);
            if run_len > 0 {
                (ws.span.start + run_len, index + 2)
            } else {
                (span_end, index + 1)
            }
        }
        _ => (span_end, index + 1),
    }
}

/// Widens a removal's own end to sweep forward over `siblings[index]`'s own
/// **Trailing comment**, when it has one (§Extent, story 29) — `true` from
/// [`is_trailing_comment`] on `siblings[index + 1]` — one sibling slot ahead
/// of [`widen_for_trailing_blank`], which this plan's caller then re-runs
/// starting from the swallowed comment's own index instead, so a Trailing
/// blank-line run right after the comment is swallowed too, matching
/// Extent's own order (Node, Trailing comment, Trailing blank lines) —
/// shared by `delete_node` (M18). Returns the widened span end and the
/// one-past-last sibling index the widened removal now covers — `index + 1`
/// when there is no Trailing comment to swallow, the same shape
/// `widen_for_trailing_blank` already uses.
pub(crate) fn widen_for_trailing_comment(
    siblings: &[Node],
    text: &str,
    index: usize,
    span_end: usize,
) -> (usize, usize) {
    match siblings.get(index + 1) {
        Some(comment) if is_trailing_comment(siblings, index + 1, text) => {
            (comment.span.end, index + 2)
        }
        _ => (span_end, index + 1),
    }
}

/// Widens a removal's own start to sweep backward through any stack of
/// leading comments directly above `siblings[index]`, each attached to
/// what follows it (the next comment back, or `siblings[index]` itself) by
/// an ordinary one-line separator — `trailing_blank_run_len == 0`, the
/// same shape a Trailing blank-line run's absence already means — stopping
/// at the first gap that isn't that shape (§Extent's **leading comments**,
/// M10) — shared by `delete_node` (M10) and `MoveTo`'s own removal step
/// (M13). Returns the one-past-last-swallowed sibling index going
/// backward — `index` itself when there is nothing to sweep.
pub(crate) fn widen_for_leading_comments(siblings: &[Node], text: &str, index: usize) -> usize {
    let mut leading_start = index;
    while leading_start >= 2 {
        let separator = &siblings[leading_start - 1];
        let comment = &siblings[leading_start - 2];
        let attached = is_hidden_whitespace(separator)
            && trailing_blank_run_len(&text[separator.span.clone()]) == 0;
        if attached && is_comment(comment) {
            leading_start -= 2;
        } else {
            break;
        }
    }
    leading_start
}

/// Forward mirror of [`widen_for_leading_comments`]: given the index of a
/// Node a search already picked as "nearest visible sibling", resolves it
/// to its real, terminal owner when it is itself a leading comment
/// attached forward to whatever follows it — walking forward through any
/// stack of comments each attached to the next by an ordinary one-line
/// separator, the same attachment rule `widen_for_leading_comments` reads
/// backward (§Extent's **leading comments**, M10). Returns `index` itself
/// when `siblings[index]` isn't a Comment, or is an orphaned one with
/// nothing attached forward — used by `mv`'s own M15 `Down`-direction
/// partner search, so it never lands on a different Node's own leading
/// comment instead of that Node itself.
pub(crate) fn widen_for_following_comments(siblings: &[Node], text: &str, index: usize) -> usize {
    let mut owner = index;
    while is_comment(&siblings[owner]) {
        let (Some(separator), Some(_next)) = (siblings.get(owner + 1), siblings.get(owner + 2))
        else {
            break;
        };
        let attached = is_hidden_whitespace(separator)
            && trailing_blank_run_len(&text[separator.span.clone()]) == 0;
        if !attached {
            break;
        }
        owner += 2;
    }
    owner
}

/// Backward mirror of [`widen_for_following_comments`]: given the index of
/// a Node a backward search already picked as "nearest visible sibling",
/// resolves it to its real owner when it is itself a **Trailing comment**
/// (§Extent, story 29) attached backward to whatever precedes it —
/// walking back through any chain of stacked Trailing comments, via
/// [`is_trailing_comment`], the same attachment rule that function reads
/// forward. Returns `index` itself when `siblings[index]` isn't a
/// Comment, or is an orphaned one with nothing attached backward — used
/// by `mv`'s own M20 `Up`-direction partner search, so it never detaches
/// a different Node's own Trailing comment from its real owner.
pub(crate) fn widen_for_preceding_comment(siblings: &[Node], text: &str, index: usize) -> usize {
    let mut owner = index;
    while is_trailing_comment(siblings, owner, text) {
        let mut i = owner;
        loop {
            if i == 0 {
                return owner;
            }
            i -= 1;
            if !is_hidden_whitespace(&siblings[i]) {
                break;
            }
        }
        owner = i;
    }
    owner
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

/// A Text Node that produces no View row (W7): plain (non-CDATA), content
/// whitespace-only, and containing a line break. `Move` skips over these
/// when finding a target's "neighbouring sibling" (§Move, M7) — ahead of
/// `view.rs`'s own row-hiding, which isn't wired up yet (M1-M7).
pub(crate) fn is_hidden_whitespace(node: &Node) -> bool {
    match plain_text_content(&node.kind) {
        Some(content) => {
            content.chars().any(|c| c == '\n' || c == '\r')
                && content.chars().all(char::is_whitespace)
        }
        None => false,
    }
}

/// Is `node` a Comment (§Extent's **leading comments**, M10) — used when
/// scanning backward from a delete's target for Comment-plus-separator
/// pairs stacked directly above it, each attached with no blank line
/// between (`trailing_blank_run_len(...) == 0`) the same way M9 reads a
/// separator's own blank-line run.
pub(crate) fn is_comment(node: &Node) -> bool {
    matches!(node.kind, NodeKind::Leaf(LeafKind::Comment { .. }))
}

/// Is `siblings[index]` a **Trailing comment** of its nearest preceding
/// real sibling (§Extent, story 29): a Comment where the source span from
/// that real sibling's end to the Comment's own start — skipping any
/// `is_hidden_whitespace` Nodes in between, since a hidden-whitespace
/// Node's own content, by definition, carries the line break that matters
/// here — contains no line break. `false` for a Comment with no real
/// sibling before it (nothing to trail). `view.rs` (row-hiding),
/// `Session::trailing_comment` (query surface, M17), and
/// [`widen_for_trailing_comment`] (`delete_node`'s own removal widening,
/// M18) are its callers; Extent-awareness for `MoveTo`/`mv` carrying a
/// Trailing comment along stays later work.
pub(crate) fn is_trailing_comment(siblings: &[Node], index: usize, text: &str) -> bool {
    if !is_comment(&siblings[index]) {
        return false;
    }
    let mut i = index;
    while i > 0 {
        i -= 1;
        if !is_hidden_whitespace(&siblings[i]) {
            return text
                .get(siblings[i].span.end..siblings[index].span.start)
                .is_some_and(|gap| !gap.contains(['\n', '\r']));
        }
    }
    false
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

/// After `apply_structural`'s plain-insert path (M4) has given a freshly
/// inserted subtree (or run of sibling subtrees) brand-new ids, swaps them
/// for `old`'s own ids (recursively, each one's own whole subtree) onto
/// `nodes`'s sibling range `start..start + old.len()` at `parent_path` —
/// the one step `MoveTo` (M11) needs beyond `InsertNode`'s own mechanism,
/// since a moved Node (and, from M13, any leading comments carried with
/// it) keeps its identity instead of getting a new one (§Node identity).
/// `parent_path` and `start` are the exact position `apply_structural`
/// just placed the range at, never searched for — `MoveTo` always knows
/// it already. A single-Node `old` (M11/M12's own call shape) is the
/// one-element case of this same range, unchanged. Falls through as `Err`
/// (mapped to a generic Refusal by the caller) if the freshly inserted
/// content doesn't actually match `old` by content, pairwise — not
/// expected, since the inserted text is `old`'s own original source text
/// verbatim, but the same defensive convention `carry_ids`'s other
/// callers already use.
pub(crate) fn carry_moved_ids(
    nodes: &[Node],
    parent_path: &[usize],
    start: usize,
    old: &[Node],
) -> Result<Vec<Node>, String> {
    let Some((&index, rest)) = parent_path.split_first() else {
        let mut result = nodes.to_vec();
        for (offset, o) in old.iter().enumerate() {
            result[start + offset] = carry_ids(o, &nodes[start + offset])?;
        }
        return Ok(result);
    };
    let mut result = nodes.to_vec();
    result[index] = Node {
        children: carry_moved_ids(&nodes[index].children, rest, start, old)?,
        ..nodes[index].clone()
    };
    Ok(result)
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
