//! **Lint**: checks the whole document and changes nothing (M31). The host
//! says when, as the core has no clock.

use crate::dtd::Schema;
use crate::reason::Reason;
use crate::snapshot::{Problem, Problems, Severity};
use crate::tree::node::{Node, NodeId, NodeKind};
use crate::validate;
use std::collections::hash_map::{Entry, HashMap};
use std::ops::Range;

/// What the last check found, **Lint** or **Validate**. It names Nodes by id,
/// so it outlives edits until the next check.
#[derive(Debug, Default)]
pub(crate) struct Lint {
    /// The document has changed since.
    pub due: bool,
    /// In document order.
    found: Vec<Found>,
    worst: Option<Severity>,
    /// Each ID that is there more than once, and how often.
    ids: Vec<(String, usize)>,
    /// By the number of the Node; those after the last have none.
    marks: Vec<Mark>,
}

#[derive(Debug)]
pub(crate) struct Found {
    pub node: NodeId,
    pub severity: Severity,
    pub message: Message,
}

#[derive(Debug)]
pub(crate) enum Message {
    /// An ID that others have too: which of `Lint::ids`, and which one of
    /// those with it, from 1.
    Duplicate(u32, u32),
    Other(Box<Reason>),
}

#[derive(Debug, Clone, Copy, Default)]
struct Mark {
    own: Option<Severity>,
    inside: Option<Severity>,
}

/// An Element, and the place of its parent in the list of them all, which is
/// in document order.
pub(crate) type Element = (NodeId, Option<u32>);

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
    /// Checks against the DTD, or, without one, for style.
    pub fn run(nodes: &[Node], schema: &Schema) -> Self {
        if let Some((dtd, root)) = schema.dtd() {
            return validate::run(nodes, dtd, root);
        }
        let mut walk = Walk::default();
        walk.siblings(nodes, None);
        let mut lint = Self::default();
        if let (Some(reason), Some(&(node, _))) = (schema.failure(), walk.elements.first()) {
            let message = Message::Other(Box::new(reason.clone()));
            let severity = Severity::Warning;
            lint.add(
                &walk.elements,
                0,
                Found {
                    node,
                    severity,
                    message,
                },
            );
        }
        for (element, found) in lint.duplicates(&walk.elements, &walk.ids, Severity::Warning) {
            lint.add(&walk.elements, element, found);
        }
        lint
    }

    /// The Elements with an ID that others have too, each with its place in
    /// `elements`.
    pub fn duplicates(
        &mut self,
        elements: &[Element],
        ids: &[(u32, &str)],
        severity: Severity,
    ) -> Vec<(u32, Found)> {
        // Each different ID gets a number, and how often it is there.
        let mut numbers = HashMap::with_capacity(ids.len());
        let mut counts: Vec<(usize, u32)> = Vec::new();
        let mut numbered = Vec::with_capacity(ids.len());
        for &(_, id) in ids {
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

        let mut all = Vec::new();
        let mut seen: Vec<u32> = Vec::new();
        for (&(element, id), number) in ids.iter().zip(numbered) {
            let (count, place) = &mut counts[number];
            if *count < 2 {
                continue;
            }
            if *place == 0 {
                self.ids.push((id.to_string(), *count));
                seen.push(0);
                *place = self.ids.len() as u32;
            }
            let id = *place - 1;
            seen[id as usize] += 1;
            let node = elements[element as usize].0;
            let message = Message::Duplicate(id, seen[id as usize]);
            all.push((
                element,
                Found {
                    node,
                    severity,
                    message,
                },
            ));
        }
        all
    }

    /// Adds what was found at an Element, or at a Leaf node right in it. Has
    /// to come in document order.
    pub fn add(&mut self, elements: &[Element], element: u32, found: Found) {
        let severity = found.severity;
        self.worst = self.worst.max(Some(severity));
        let (id, parent) = elements[element as usize];
        let own = &mut self.mark_of(found.node).own;
        *own = (*own).max(Some(severity));
        let mut around = if found.node == id {
            parent
        } else {
            Some(element)
        };
        self.found.push(found);
        while let Some(element) = around {
            let (id, next) = elements[element as usize];
            let inside = &mut self.mark_of(id).inside;
            if *inside >= Some(severity) {
                return; // and so have all around it
            }
            *inside = Some(severity);
            around = next;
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
            worst: self.worst,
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
            .map(|found| Problem {
                node: found.node,
                severity: found.severity,
                message: match &found.message {
                    &Message::Duplicate(id, nth) => {
                        let (id, count) = &self.ids[id as usize];
                        Reason::DuplicateId(id.clone(), nth as usize, *count)
                    }
                    Message::Other(reason) => (**reason).clone(),
                },
            })
            .collect()
    }
}
