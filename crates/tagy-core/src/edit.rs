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
    let nodes = project::project(&root);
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
