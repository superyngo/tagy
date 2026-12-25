//! Undo and redo (§Undo and redo): one [`Step`] per edit, holding only what
//! changed. Nothing here knows any Intent.

use crate::edit::{self, Doc, Edit, Run, Splice};
use crate::syntax::SourceFormat;
use crate::tree::node::{Node, NodeId};
use crate::tree::search::Search;

/// Where two lists differ: at `at`, `old` was replaced by `new`.
#[derive(Debug)]
pub(crate) struct Change<T> {
    pub at: usize,
    pub old: T,
    pub new: T,
}

/// One [`Edit`] that has been made: how to take it back and make it again.
#[derive(Debug)]
pub(crate) struct Part {
    undo: Vec<Splice>,
    redo: Vec<Splice>,
    /// The run as it is without the edit, and with it.
    before: Run,
    after: Run,
    /// Over every Node id in the run, in document order: parsing gives the
    /// Nodes back, but not their ids.
    ids: Change<Vec<NodeId>>,
}

#[derive(Debug)]
struct Step {
    parts: Vec<Part>,
    selected_before: Option<NodeId>,
    selected_after: Option<NodeId>,
}

impl Part {
    /// Makes `edit`.
    pub fn make(text: &mut String, nodes: &mut Vec<Node>, search: &Search, edit: Edit) -> Self {
        let Edit {
            run: before,
            splices,
            nodes: new,
        } = edit;
        let (mut undo, mut redo) = (Vec::new(), Vec::new());
        let mut growth = 0;
        for splice in splices {
            let change = text_change(&text[splice.range.clone()], &splice.text);
            let at = splice.range.start + change.at;
            let at_after = at.wrapping_add_signed(growth);
            let old_end = at + change.old.len();
            growth += change.new.len() as isize - change.old.len() as isize;
            undo.push(Splice {
                range: at_after..at_after + change.new.len(),
                text: change.old,
            });
            redo.push(Splice {
                range: at..old_end,
                text: change.new,
            });
        }
        let ids_after = if before.tags_only {
            Vec::new()
        } else {
            edit::document_order_ids(&new)
        };
        let ids = ids_change(&run_ids(nodes, &before), &ids_after);
        let after = Run {
            range: before.range.start..before.range.start + new.len(),
            ..before.clone()
        };
        let respaced = edit::put(text, nodes, &before, &redo, new);
        search.count_run(nodes, text, &after, respaced);
        Self {
            undo,
            redo,
            before,
            after,
            ids,
        }
    }

    pub fn undo(
        &self,
        text: &mut String,
        nodes: &mut Vec<Node>,
        search: &Search,
        format: SourceFormat,
    ) {
        self.replace(
            (text, nodes, search, format),
            (&self.after, &self.before),
            &self.undo,
            (&self.ids.new, &self.ids.old),
        );
    }

    pub fn redo(
        &self,
        text: &mut String,
        nodes: &mut Vec<Node>,
        search: &Search,
        format: SourceFormat,
    ) {
        self.replace(
            (text, nodes, search, format),
            (&self.before, &self.after),
            &self.redo,
            (&self.ids.old, &self.ids.new),
        );
    }

    fn replace(
        &self,
        (text, nodes, search, format): (&mut String, &mut Vec<Node>, &Search, SourceFormat),
        (run, after): (&Run, &Run),
        splices: &[Splice],
        (ids_from, ids_to): (&[NodeId], &[NodeId]),
    ) {
        let doc = Doc {
            text,
            nodes,
            format,
        };
        if edit::parse_run(doc, run, splices).is_err() {
            {
                let r = &splices[0].range;
                let (a, b) = (
                    doc.text.floor_char_boundary(r.start.saturating_sub(60)),
                    doc.text
                        .ceil_char_boundary((r.end + 60).min(doc.text.len())),
                );
                eprintln!(
                    "RUN {run:?} {splices:?}
BEFORE {:?}
CUT {:?}
AFTER {:?}
OLD {:?}",
                    &doc.text[a..r.start],
                    &doc.text[r.clone()],
                    &doc.text[r.end..b],
                    &edit::children_at(nodes, &run.parent_path)[run.range.clone()]
                );
            }
        }
        let mut new = edit::parse_run(doc, run, splices)
            .expect("this exact text parsed when it was first reached");
        if !run.tags_only {
            let mut ids = run_ids(nodes, run);
            let at = self.ids.at;
            ids.splice(at..at + ids_from.len(), ids_to.iter().copied());
            let assigned = edit::assign_ids(&mut new, &ids);
            debug_assert!(assigned, "the same text gives the same number of Nodes");
        }
        let respaced = edit::put(text, nodes, run, splices, new);
        search.count_run(nodes, text, after, respaced);
    }

    /// Whether the text or any id is another one now.
    pub fn changes_something(&self) -> bool {
        let mut texts = self.undo.iter().zip(&self.redo);
        texts.any(|(a, b)| a.text != b.text) || self.ids.old != self.ids.new
    }

    /// Where the edit was made, as it is with the edit.
    pub fn place(&self) -> &Run {
        &self.after
    }
}

/// The ids a [`Part`] of `run` keeps track of; none of them change when only
/// tags do.
fn run_ids(nodes: &[Node], run: &Run) -> Vec<NodeId> {
    if run.tags_only {
        return Vec::new();
    }
    edit::document_order_ids(&edit::children_at(nodes, &run.parent_path)[run.range.clone()])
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

impl History {
    /// For a document just loaded, so just as saved.
    pub fn new() -> Self {
        Self {
            steps: Vec::new(),
            applied: 0,
            saved: Some(0),
        }
    }

    /// For a document that is not what is on disk.
    pub fn never_saved() -> Self {
        Self {
            saved: None,
            ..Self::new()
        }
    }

    /// Records one edit, made in `parts`, and drops the steps that could be
    /// redone.
    pub fn record(
        &mut self,
        parts: Vec<Part>,
        selected_before: Option<NodeId>,
        selected_after: Option<NodeId>,
    ) {
        self.steps.truncate(self.applied);
        if self.saved.is_some_and(|saved| saved > self.applied) {
            self.saved = None;
        }
        self.steps.push(Step {
            parts,
            selected_before,
            selected_after,
        });
        self.applied += 1;
    }

    pub fn can_undo(&self) -> bool {
        self.applied > 0
    }

    /// Where the text ends that the next undo brings back.
    pub fn undo_place(&self) -> Option<usize> {
        let step = &self.steps[self.applied.checked_sub(1)?];
        step.parts[0].undo.first().map(Splice::end)
    }

    /// Where the text ends that the next redo brings back.
    pub fn redo_place(&self) -> Option<usize> {
        let step = self.steps.get(self.applied)?;
        step.parts.last()?.redo.last().map(Splice::end)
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

    /// Takes the last edit back and returns what was selected before it, and
    /// where the edit was. `None` when there is nothing to undo.
    pub fn undo(
        &mut self,
        text: &mut String,
        nodes: &mut Vec<Node>,
        search: &Search,
        format: SourceFormat,
    ) -> Option<(Option<NodeId>, &Run)> {
        let step = &self.steps[self.applied.checked_sub(1)?];
        for part in step.parts.iter().rev() {
            part.undo(text, nodes, search, format);
        }
        self.applied -= 1;
        Some((step.selected_before, &step.parts[0].before))
    }

    /// Makes the last undone edit again and returns what was selected after
    /// it, and where the edit is. `None` when there is nothing to redo.
    pub fn redo(
        &mut self,
        text: &mut String,
        nodes: &mut Vec<Node>,
        search: &Search,
        format: SourceFormat,
    ) -> Option<(Option<NodeId>, &Run)> {
        let step = self.steps.get(self.applied)?;
        for part in &step.parts {
            part.redo(text, nodes, search, format);
        }
        self.applied += 1;
        Some((step.selected_after, &step.parts[step.parts.len() - 1].after))
    }
}

pub(crate) fn text_change(old: &str, new: &str) -> Change<String> {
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
