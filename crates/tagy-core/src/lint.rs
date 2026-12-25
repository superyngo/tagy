//! **Lint**: checks the whole document and changes nothing (M31). The host
//! says when, as the core has no clock.

use crate::reason::Reason;
use crate::snapshot::{Problem, Problems, Severity};
use crate::tree::node::{Node, NodeId, NodeKind};
use std::collections::hash_map::{Entry, HashMap};
use std::ops::Range;

/// What the last check found. It names Nodes by id, so it outlives edits
/// until the next check.
#[derive(Debug, Default)]
pub(crate) struct Lint {
    /// The document has changed since.
    pub due: bool,
    /// In document order.
    found: Vec<Found>,
    /// Each ID that is there more than once, and how often.
    ids: Vec<(String, usize)>,
    /// By the number of the Node; those after the last have none.
    marks: Vec<Mark>,
}

/// An Element with an ID that others have too.
#[derive(Debug)]
struct Found {
    node: NodeId,
    /// Which of `Lint::ids`.
    id: u32,
    /// Which one of those with this ID, from 1.
    nth: u32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Mark {
    own: Option<Severity>,
    inside: Option<Severity>,
}

/// An Element, and the place of its parent in `Walk::elements`.
type Element = (NodeId, Option<u32>);

#[derive(Default)]
struct Walk<'a> {
    elements: Vec<Element>,
    /// Which Element has which ID.
    ids: Vec<(u32, &'a str)>,
}

impl<'a> Walk<'a> {
    fn siblings(&mut self, nodes: &'a [Node], parent: Option<u32>) {
        for node in nodes {
            let NodeKind::Element { attributes, .. } = &node.kind else {
                continue;
            };
            let element = self.elements.len() as u32;
            self.elements.push((node.id, parent));
            let mut first = None;
            for (name, value) in attributes {
                // `id` and `xml:id` with the same value are one ID.
                let is_id = name == "id" || name == "xml:id";
                if is_id && !value.is_empty() && first != Some(value) {
                    self.ids.push((element, value));
                    first = Some(value);
                }
            }
            self.siblings(&node.children, Some(element));
        }
    }
}

impl Lint {
    pub fn run(nodes: &[Node]) -> Self {
        let mut walk = Walk::default();
        walk.siblings(nodes, None);

        // Each different ID gets a number, and how often it is there.
        let mut numbers = HashMap::with_capacity(walk.ids.len());
        let mut counts: Vec<(usize, u32)> = Vec::new();
        let mut numbered = Vec::with_capacity(walk.ids.len());
        for &(_, id) in &walk.ids {
            let number = match numbers.entry(id) {
                Entry::Occupied(entry) => *entry.get(),
                Entry::Vacant(entry) => {
                    counts.push((0, 0));
                    *entry.insert(counts.len() - 1)
                }
            };
            counts[number].0 += 1;
            numbered.push(number);
        }

        let mut lint = Self::default();
        let mut seen: Vec<u32> = Vec::new();
        for (&(element, id), number) in walk.ids.iter().zip(numbered) {
            let (count, place) = &mut counts[number];
            if *count < 2 {
                continue;
            }
            if *place == 0 {
                lint.ids.push((id.to_string(), *count));
                seen.push(0);
                *place = lint.ids.len() as u32;
            }
            let node = walk.elements[element as usize].0;
            let id = *place - 1;
            seen[id as usize] += 1;
            let nth = seen[id as usize];
            lint.found.push(Found { node, id, nth });
            lint.mark(&walk.elements, element, Severity::Warning);
        }
        lint
    }

    fn mark(&mut self, elements: &[Element], element: u32, severity: Severity) {
        let (id, mut parent) = elements[element as usize];
        let own = &mut self.mark_of(id).own;
        *own = (*own).max(Some(severity));
        while let Some(element) = parent {
            let (id, next) = elements[element as usize];
            let inside = &mut self.mark_of(id).inside;
            if *inside >= Some(severity) {
                return; // and so have all around it
            }
            *inside = Some(severity);
            parent = next;
        }
    }

    fn mark_of(&mut self, id: NodeId) -> &mut Mark {
        if self.marks.len() <= id.index() {
            self.marks.resize(id.index() + 1, Mark::default());
        }
        &mut self.marks[id.index()]
    }

    /// The most severe **Problem** of a Node, and of all inside it when
    /// that is `closed`.
    pub fn severity(&self, id: NodeId, closed: bool) -> Option<Severity> {
        let mark = self.marks.get(id.index())?;
        match closed {
            true => mark.own.max(mark.inside),
            false => mark.own,
        }
    }

    /// The Node of the **Problem** with this number.
    pub fn node(&self, index: usize) -> Option<NodeId> {
        self.found.get(index).map(|found| found.node)
    }

    pub fn state(&self, selected: Option<NodeId>) -> Problems {
        let of_selected = selected.filter(|&id| self.severity(id, false).is_some());
        Problems {
            total: self.found.len(),
            current: of_selected
                .and_then(|id| self.found.iter().position(|found| found.node == id)),
            check_due: self.due,
        }
    }

    pub fn list(&self, range: Range<usize>) -> Vec<Problem> {
        let end = range.end.min(self.found.len());
        let start = range.start.min(end);
        let found = self.found[start..end].iter();
        found
            .map(|&Found { node, id, nth }| {
                let (id, count) = &self.ids[id as usize];
                Problem {
                    node,
                    severity: Severity::Warning,
                    message: Reason::DuplicateId(id.clone(), nth as usize, *count),
                }
            })
            .collect()
    }
}
