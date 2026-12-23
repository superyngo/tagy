//! Undo and redo (§Undo and redo): one [`Step`] per edit, holding only what
//! changed. A step is found by comparing the document before and after, so
//! nothing here knows any Intent.

use crate::edit;
use crate::tree::node::{Node, NodeId};

/// Where two lists differ: at `at`, `old` was replaced by `new`.
#[derive(Debug)]
struct Change<T> {
    at: usize,
    old: T,
    new: T,
}

#[derive(Debug)]
struct Step {
    text: Change<String>,
    /// Over every Node id in document order: reparsing gives the Nodes
    /// back, but not their ids.
    ids: Change<Vec<NodeId>>,
    selected_before: Option<NodeId>,
    selected_after: Option<NodeId>,
}

#[derive(Debug)]
pub(crate) struct History {
    steps: Vec<Step>,
    /// How many of `steps` are applied; the rest can be redone.
    applied: usize,
    /// `applied` when the document was last saved. `None` once a new edit
    /// has dropped the steps that led there.
    saved: Option<usize>,
}

/// The text, Nodes and selection an edit starts from or results in.
#[derive(Clone, Copy)]
pub(crate) struct State<'a> {
    pub text: &'a str,
    pub nodes: &'a [Node],
    pub selected: Option<NodeId>,
}

impl History {
    /// For a document just loaded, so just as saved.
    pub fn new() -> Self {
        Self {
            steps: Vec::new(),
            applied: 0,
            saved: Some(0),
        }
    }

    /// Records one edit and drops the steps that could be redone. Nothing
    /// is recorded when neither the text nor any id changed.
    pub fn record(&mut self, old: State, new: State) {
        let ids = ids_change(
            &edit::document_order_ids(old.nodes),
            &edit::document_order_ids(new.nodes),
        );
        if old.text == new.text && ids.old == ids.new {
            return;
        }
        self.steps.truncate(self.applied);
        if self.saved.is_some_and(|saved| saved > self.applied) {
            self.saved = None;
        }
        self.steps.push(Step {
            text: text_change(old.text, new.text),
            ids,
            selected_before: old.selected,
            selected_after: new.selected,
        });
        self.applied += 1;
    }

    pub fn can_undo(&self) -> bool {
        self.applied > 0
    }

    pub fn can_redo(&self) -> bool {
        self.applied < self.steps.len()
    }

    pub fn unsaved(&self) -> bool {
        self.saved != Some(self.applied)
    }

    pub fn mark_saved(&mut self) {
        self.saved = Some(self.applied);
    }

    /// Takes the last edit back and returns what was selected before it.
    /// `None` when there is nothing to undo.
    pub fn undo(&mut self, text: &mut String, nodes: &mut Vec<Node>) -> Option<Option<NodeId>> {
        let step = &self.steps[self.applied.checked_sub(1)?];
        replace(
            text,
            nodes,
            step,
            (&step.text.new, &step.text.old),
            (&step.ids.new, &step.ids.old),
        );
        self.applied -= 1;
        Some(step.selected_before)
    }

    /// Makes the last undone edit again and returns what was selected after
    /// it. `None` when there is nothing to redo.
    pub fn redo(&mut self, text: &mut String, nodes: &mut Vec<Node>) -> Option<Option<NodeId>> {
        let step = self.steps.get(self.applied)?;
        replace(
            text,
            nodes,
            step,
            (&step.text.old, &step.text.new),
            (&step.ids.old, &step.ids.new),
        );
        self.applied += 1;
        Some(step.selected_after)
    }
}

/// Swaps each pair's first for its second at `step`'s two places.
fn replace(
    text: &mut String,
    nodes: &mut Vec<Node>,
    step: &Step,
    (text_from, text_to): (&str, &str),
    (ids_from, ids_to): (&[NodeId], &[NodeId]),
) {
    let at = step.text.at;
    text.replace_range(at..at + text_from.len(), text_to);
    let mut ids = edit::document_order_ids(nodes);
    let at = step.ids.at;
    ids.splice(at..at + ids_from.len(), ids_to.iter().copied());
    *nodes = edit::reparse(text).expect("this exact text parsed when it was first reached");
    let assigned = edit::assign_ids(nodes, &ids);
    debug_assert!(assigned, "the same text gives the same number of Nodes");
}

fn text_change(old: &str, new: &str) -> Change<String> {
    let (mut start, _) = common_ends(old.as_bytes(), new.as_bytes());
    while !(old.is_char_boundary(start) && new.is_char_boundary(start)) {
        start -= 1;
    }
    let (_, mut end) = common_ends(&old.as_bytes()[start..], &new.as_bytes()[start..]);
    while !(old.is_char_boundary(old.len() - end) && new.is_char_boundary(new.len() - end)) {
        end -= 1;
    }
    Change {
        at: start,
        old: old[start..old.len() - end].to_string(),
        new: new[start..new.len() - end].to_string(),
    }
}

fn ids_change(old: &[NodeId], new: &[NodeId]) -> Change<Vec<NodeId>> {
    let (start, end) = common_ends(old, new);
    Change {
        at: start,
        old: old[start..old.len() - end].to_vec(),
        new: new[start..new.len() - end].to_vec(),
    }
}

/// How many items `old` and `new` share at the start, and then at the end
/// of what is left.
fn common_ends<T: PartialEq>(old: &[T], new: &[T]) -> (usize, usize) {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `é` and `è` share their first byte, `é` and `ĩ` their last.
    #[test]
    fn a_text_change_never_splits_a_character() {
        for (old, new) in [("aéb", "aèb"), ("aéb", "aĩb"), ("éé", "é"), ("", "é")] {
            let change = text_change(old, new);
            let mut text = old.to_string();
            text.replace_range(change.at..change.at + change.old.len(), &change.new);
            assert_eq!(text, new);
        }
    }
}
