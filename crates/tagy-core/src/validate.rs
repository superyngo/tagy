//! **Validate**: checks the whole document against its DTD (M32). Names are
//! compared as they are written, as a DTD knows no namespaces.

use crate::dtd::{Attribute, AttributeDefault, AttributeKind, Content, Dtd, Element, Name, START};
use crate::lint::{self, Found, Lint, Message};
use crate::reason::Reason;
use crate::snapshot::Severity;
use crate::syntax::xml::{is_name, is_name_char};
use crate::tree::node::{LeafKind, Node, NodeId, NodeKind};
use std::collections::HashSet;

/// More names than this say nothing about what is meant.
const MAX_EXPECTED: usize = 5;

/// The numbers of the names met last. Most names come again and again, and
/// this is much faster than to look each one up.
struct Known<'a> {
    dtd: &'a Dtd,
    /// By `Known::place`.
    last: Vec<(&'a str, Option<Name>)>,
}

impl<'a> Known<'a> {
    const PLACES: usize = 256;

    fn place(name: &str) -> usize {
        let bytes = name.as_bytes();
        let at = |at: usize| usize::from(bytes.get(at).copied().unwrap_or_default());
        let end = bytes.len().saturating_sub(1);
        (bytes.len() * 31 + at(0) * 7 + at(end / 2) * 13 + at(end)) % Self::PLACES
    }

    fn number_of(&mut self, name: &'a str) -> Option<Name> {
        let last = &mut self.last[Self::place(name)];
        if last.0 != name {
            *last = (name, self.dtd.number_of(name));
        }
        last.1
    }
}

struct Walk<'a> {
    dtd: &'a Dtd,
    known: Known<'a>,
    /// The names of the DTD, by number.
    names: Vec<&'a str>,
    elements: Vec<lint::Element>,
    ids: Vec<(u32, &'a str)>,
    /// The IDs that an Element refers to.
    references: Vec<(u32, &'a str)>,
    /// Each with the place of its Element.
    found: Vec<(u32, Found)>,
}

pub(crate) fn run(nodes: &[Node], dtd: &Dtd, root: &str) -> Lint {
    let mut walk = Walk {
        dtd,
        known: Known {
            dtd,
            last: vec![("", None); Known::PLACES],
        },
        names: dtd.names(),
        elements: Vec::new(),
        ids: Vec::new(),
        references: Vec::new(),
        found: Vec::new(),
    };
    for node in nodes {
        if let NodeKind::Element { tag, .. } = &node.kind {
            if tag != root {
                walk.report(0, node.id, Reason::OtherRoot(root.into(), tag.clone()));
            }
            let name = walk.known.number_of(tag);
            walk.element(node, name, None);
        }
    }
    let Walk {
        elements,
        ids,
        references,
        mut found,
        ..
    } = walk;
    let mut lint = Lint::default();
    if !references.is_empty() {
        let known: HashSet<&str> = ids.iter().map(|&(_, id)| id).collect();
        for (element, id) in references {
            if !known.contains(id) {
                let node = elements[element as usize].0;
                found.push((element, error(node, Reason::NoSuchId(id.into()))));
            }
        }
    }
    found.extend(lint.duplicates(&elements, &ids, Severity::Error));
    // Stable: those of one Element stay in the order they were found in.
    found.sort_by_key(|&(element, _)| element);
    for (element, found) in found {
        lint.add(&elements, element, found);
    }
    lint
}

fn error(node: NodeId, reason: Reason) -> Found {
    let message = Message::Other(Box::new(reason));
    Found {
        node,
        severity: Severity::Error,
        message,
    }
}

impl<'a> Walk<'a> {
    fn report(&mut self, element: u32, node: NodeId, reason: Reason) {
        self.found.push((element, error(node, reason)));
    }

    /// `name` is the number of its tag.
    fn element(&mut self, node: &'a Node, name: Option<Name>, parent: Option<u32>) {
        let NodeKind::Element {
            tag, attributes, ..
        } = &node.kind
        else {
            return;
        };
        let place = self.elements.len() as u32;
        self.elements.push((node.id, parent));
        let dtd = self.dtd;
        let declared = name.map(|name| &dtd.elements[name as usize]);
        let Some((declared, content)) = declared.and_then(|d| Some((d, d.content.as_ref()?)))
        else {
            self.report(place, node.id, Reason::ElementNotDeclared(tag.clone()));
            for child in &node.children {
                if let NodeKind::Element { tag, .. } = &child.kind {
                    let name = self.known.number_of(tag);
                    self.element(child, name, Some(place));
                }
            }
            return;
        };
        self.attributes(node.id, tag, attributes, declared, place);
        match content {
            Content::Empty => {
                if let Some(child) = node.children.first() {
                    self.report(place, child.id, Reason::MustBeEmpty(tag.clone()));
                }
                self.children(node, place, |_, _, _| true);
            }
            Content::Any => self.children(node, place, |_, _, _| true),
            Content::Mixed(names) => self.children(node, place, |walk, child, name| {
                let fits = name.is_some_and(|name| names.contains(&name));
                if !fits {
                    walk.not_allowed(child, name, tag, Vec::new());
                }
                fits
            }),
            Content::Children(_) => self.ordered(node, tag, declared, place),
        }
    }

    /// The children that are Elements, each given to `fits` until one does
    /// not.
    fn children(
        &mut self,
        node: &'a Node,
        place: u32,
        mut fits: impl FnMut(&mut Self, &'a Node, Option<Name>) -> bool,
    ) {
        let mut goes_on = true;
        for child in &node.children {
            if let NodeKind::Element { tag, .. } = &child.kind {
                let name = self.known.number_of(tag);
                goes_on = goes_on && fits(self, child, name);
                self.element(child, name, Some(place));
            }
        }
    }

    fn ordered(&mut self, node: &'a Node, tag: &str, declared: &Element, place: u32) {
        let Some(order) = &declared.order else {
            return;
        };
        // None after a child that does not fit, or an entity that may have
        // any Elements in it.
        let mut state = Some(START);
        let mut has_text = false;
        for child in &node.children {
            match &child.kind {
                NodeKind::Element { tag: child_tag, .. } => {
                    let name = self.known.number_of(child_tag);
                    if let Some(before) = state {
                        state = name.and_then(|name| order.after(before, name));
                        if state.is_none() {
                            let expected = self.expected(order.expected(before));
                            self.not_allowed(child, name, tag, expected);
                        }
                    }
                    self.element(child, name, Some(place));
                }
                NodeKind::Leaf(LeafKind::Text { content, cdata, .. }) => {
                    if !cdata && content.bytes().all(|b| b.is_ascii_whitespace()) {
                        continue;
                    }
                    if !cdata && self.has_unknown_entity(content) {
                        state = None;
                    } else if !has_text {
                        has_text = true;
                        self.report(place, child.id, Reason::TextNotAllowed(tag.into()));
                    }
                }
                NodeKind::Leaf(_) => {}
            }
        }
        if let Some(state) = state.filter(|&state| !order.is_done(state)) {
            let expected = self.expected(order.expected(state));
            self.report(place, node.id, Reason::ChildMissing(tag.into(), expected));
        }
    }

    /// None when there are too many.
    fn expected(&self, names: impl ExactSizeIterator<Item = Name>) -> Vec<String> {
        match names.len() {
            0..=MAX_EXPECTED => names.map(|n| self.names[n as usize].to_string()).collect(),
            _ => Vec::new(),
        }
    }

    /// Nothing for one that is not declared: that is reported at itself.
    fn not_allowed(
        &mut self,
        child: &Node,
        name: Option<Name>,
        parent: &str,
        expected: Vec<String>,
    ) {
        let is_declared = |name: Name| self.dtd.elements[name as usize].content.is_some();
        let NodeKind::Element { tag, .. } = &child.kind else {
            return;
        };
        if name.is_some_and(is_declared) {
            let reason = Reason::ElementNotAllowed(tag.clone(), parent.into(), expected);
            // It comes next in the list of Elements.
            let place = self.elements.len() as u32;
            self.report(place, child.id, reason);
        }
    }

    /// Whether the text has an entity that may stand for Elements.
    fn has_unknown_entity(&self, text: &str) -> bool {
        text.split('&').skip(1).any(|rest| {
            let name = rest.split(';').next().unwrap_or_default();
            let is_text = name.starts_with('#')
                || matches!(name, "lt" | "gt" | "amp" | "apos" | "quot")
                || self.dtd.texts.contains(name);
            !is_text
        })
    }

    fn attributes(
        &mut self,
        node: NodeId,
        tag: &str,
        attributes: &'a [(String, String)],
        declared: &Element,
        place: u32,
    ) {
        for (name, value) in attributes {
            let known = self.known.number_of(name);
            match known.and_then(|name| declared.attribute(name)) {
                Some(attribute) => {
                    if let Some(reason) = self.value(attribute, value, place) {
                        self.report(place, node, reason);
                    }
                }
                None if name == "xmlns" || name.starts_with("xmlns:") => {}
                None => {
                    let reason = Reason::AttributeNotDeclared(name.clone(), tag.into());
                    self.report(place, node, reason);
                }
            }
        }
        for &required in &declared.required {
            let name = self.names[declared.attributes[required].name as usize];
            if attributes.iter().all(|(there, _)| there != name) {
                let reason = Reason::AttributeMissing(name.into(), tag.into());
                self.report(place, node, reason);
            }
        }
    }

    /// Why the value does not fit. One with an entity in it is not looked at.
    fn value(&mut self, attribute: &Attribute, value: &'a str, place: u32) -> Option<Reason> {
        if value.contains('&') {
            return None;
        }
        let name = self.names[attribute.name as usize];
        let name = || name.to_string();
        // Only a CDATA value keeps its spaces.
        let mut words = value.split_ascii_whitespace();
        let one = value.trim_ascii();
        let fits = match &attribute.kind {
            AttributeKind::Text => true,
            AttributeKind::Id | AttributeKind::IdRef | AttributeKind::Name => is_name(one),
            AttributeKind::IdRefs | AttributeKind::Names => {
                !one.is_empty() && words.clone().all(is_name)
            }
            AttributeKind::Token => !one.is_empty() && one.chars().all(is_name_char),
            AttributeKind::Tokens => {
                !one.is_empty() && words.clone().all(|word| word.chars().all(is_name_char))
            }
            AttributeKind::OneOf(values) => {
                if !values.iter().any(|value| **value == *one) {
                    let values = values.iter().map(|value| value.to_string());
                    let reason = Reason::ValueNotInList(name(), value.into(), values.collect());
                    return Some(reason);
                }
                true
            }
        };
        if !fits {
            return Some(Reason::ValueNoName(name(), value.into()));
        }
        match attribute.kind {
            AttributeKind::Id => self.ids.push((place, one)),
            AttributeKind::IdRef | AttributeKind::IdRefs => {
                self.references.extend(words.clone().map(|id| (place, id)));
            }
            _ => {}
        }
        if let AttributeDefault::Fixed(fixed) = &attribute.default {
            let same = match attribute.kind {
                AttributeKind::Text => {
                    let space = |b: u8| if b.is_ascii_whitespace() { b' ' } else { b };
                    fixed.bytes().map(space).eq(value.bytes().map(space))
                }
                _ => fixed.split_ascii_whitespace().eq(words.by_ref()),
            };
            if !same && !fixed.contains('&') {
                return Some(Reason::ValueFixed(name(), fixed.to_string()));
            }
        }
        None
    }
}
