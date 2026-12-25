//! **Lint**: checks the whole document and changes nothing (M31). The host
//! says when, as the core has no clock.

use crate::dtd::Schema;
use crate::edit::{self, is_left_open, Doc};
use crate::reason::Reason;
use crate::snapshot::{Problem, Problems, Severity};
use crate::syntax::{html, SourceFormat};
use crate::tree::node::{Node, NodeId, NodeKind};
use crate::validate;
use std::collections::hash_map::{Entry, HashMap};
use std::collections::HashSet;
use std::ops::Range;

mod markdown;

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

impl Found {
    fn new(node: NodeId, severity: Severity, reason: Reason) -> Self {
        let message = Message::Other(Box::new(reason));
        Self {
            node,
            severity,
            message,
        }
    }
}

/// What a **Lint fix** does to the Node of its **Problem**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fix {
    RenameTag(String),
    SetLevel(usize),
}

impl Fix {
    fn of(reason: &Reason) -> Option<Self> {
        match reason {
            Reason::TagCase(start, _) => Some(Self::RenameTag(start.to_ascii_lowercase())),
            Reason::HeadingSkips(_, before) => Some(Self::SetLevel(before + 1)),
            _ => None,
        }
    }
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

/// Elements whose end tag HTML lets out. The parser ends them only where that
/// is allowed.
const OPTIONAL_END: &[&str] = &[
    "body", "caption", "colgroup", "dd", "dt", "head", "html", "li", "optgroup", "option", "p",
    "rb", "rp", "rt", "rtc", "tbody", "td", "tfoot", "th", "thead", "tr",
];

/// Section "Obsolete features" of the WHATWG HTML Living Standard.
const DEPRECATED: &[&str] = &[
    "acronym",
    "applet",
    "basefont",
    "bgsound",
    "big",
    "blink",
    "center",
    "dir",
    "font",
    "frame",
    "frameset",
    "isindex",
    "keygen",
    "listing",
    "marquee",
    "menuitem",
    "multicol",
    "nextid",
    "nobr",
    "noembed",
    "noframes",
    "param",
    "plaintext",
    "rb",
    "rtc",
    "spacer",
    "strike",
    "tt",
    "xmp",
];

/// The walk over an HTML document.
struct Page<'a> {
    doc: Doc<'a>,
    elements: Vec<Element>,
    found: Vec<(u32, Found)>,
    ids: Vec<(u32, &'a str)>,
    /// Anchors as in `<a name="here">`.
    names: Vec<&'a str>,
    /// Which Element links to which place in the document.
    links: Vec<(u32, &'a str)>,
}

impl<'a> Page<'a> {
    fn new(doc: Doc<'a>) -> Self {
        Self {
            doc,
            elements: Vec::new(),
            found: Vec::new(),
            ids: Vec::new(),
            names: Vec::new(),
            links: Vec::new(),
        }
    }

    /// `inside`: the part of the text these `nodes` are in; `drawing`: in an
    /// SVG or MathML.
    fn siblings(
        &mut self,
        nodes: &'a [Node],
        parent: Option<u32>,
        inside: Range<usize>,
        drawing: bool,
    ) {
        let mut end = inside.start;
        for node in nodes {
            self.end_tags(end..node.span.start, parent, node.id);
            end = node.span.end;
            if let NodeKind::Element { .. } = node.kind {
                self.element(node, parent, drawing);
            }
        }
        // With no Node at all there is none to report anything at.
        let around = parent.map(|parent| self.elements[parent as usize].0);
        if let Some(beside) = around.or(nodes.last().map(|node| node.id)) {
            self.end_tags(end..inside.end, parent, beside);
        }
    }

    /// Reports the end tags in `gap`, where no Node is, at the Element around
    /// them; outside of any at the last Element, or at `beside`.
    fn end_tags(&mut self, gap: Range<usize>, parent: Option<u32>, beside: NodeId) {
        let gap = &self.doc.text[gap];
        if gap.trim_ascii().is_empty() {
            return;
        }
        for tag in html::end_tags(gap) {
            if self.elements.is_empty() {
                self.elements.push((beside, None));
            }
            let element = parent.unwrap_or(self.elements.len() as u32 - 1);
            self.report(element, Severity::Warning, Reason::ClosesNothing(tag));
        }
    }

    fn report(&mut self, element: u32, severity: Severity, reason: Reason) {
        let node = self.elements[element as usize].0;
        let found = Found::new(node, severity, reason);
        self.found.push((element, found));
    }

    fn element(&mut self, node: &'a Node, parent: Option<u32>, drawing: bool) {
        let NodeKind::Element {
            tag,
            attributes,
            close_tag_name_span,
            ..
        } = &node.kind
        else {
            return;
        };
        let element = self.elements.len() as u32;
        self.elements.push((node.id, parent));
        let name = html::lower(tag);
        let drawing = drawing || matches!(&*name, "svg" | "math");

        if is_left_open(node) && (drawing || !OPTIONAL_END.contains(&&*name)) {
            self.report(element, Severity::Warning, Reason::NoEndTag(tag.clone()));
        }
        for (index, (attribute, _)) in attributes.iter().enumerate() {
            let is_same = |(other, _): &&(String, String)| other.eq_ignore_ascii_case(attribute);
            // Only at the second: a third is the same mistake.
            if attributes[..index].iter().filter(is_same).count() == 1 {
                let reason = Reason::AttributeTwice(attribute.clone());
                self.report(element, Severity::Warning, reason);
            }
        }
        if let Some(close) = close_tag_name_span {
            let close = &self.doc.text[close.clone()];
            if close != tag {
                let reason = Reason::TagCase(tag.clone(), close.to_string());
                self.report(element, Severity::Info, reason);
            }
        }
        if !drawing && DEPRECATED.contains(&&*name) {
            self.report(element, Severity::Info, Reason::Deprecated(tag.clone()));
        }

        // Browsers take the first of two.
        let value = |name: &str| {
            let found = attributes
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name));
            found.map(|(_, value)| value.as_str())
        };
        if let Some(id) = value("id").filter(|id| !id.is_empty()) {
            self.ids.push((element, id));
        }
        if &*name == "a" {
            self.names.extend(value("name"));
        }
        if matches!(&*name, "a" | "area") {
            let target = value("href").and_then(|href| href.trim().strip_prefix('#'));
            // The start of the page is always there.
            let is_start = |target: &&str| target.is_empty() || target.eq_ignore_ascii_case("top");
            if let Some(target) = target.filter(|target| !is_start(target)) {
                self.links.push((element, target));
            }
        }

        let (open, close) = edit::tag_spans(node);
        // What stands in a `<foreignObject>` is HTML again.
        let drawing = drawing && !html::has_html_inside(&name);
        self.siblings(
            &node.children,
            Some(element),
            open.end..close.start,
            drawing,
        );
    }
}

impl Lint {
    /// Checks against the DTD, or, without one, for style.
    pub fn run(doc: Doc, schema: &Schema) -> Self {
        match doc.format {
            SourceFormat::Xml => {}
            SourceFormat::Html => return Self::of_page(doc),
            SourceFormat::Markdown => return Self::of_markdown(doc.nodes),
        }
        let nodes = doc.nodes;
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

    fn of_page(doc: Doc) -> Self {
        let mut page = Page::new(doc);
        page.siblings(doc.nodes, None, 0..doc.text.len(), false);
        let mut lint = Self::default();
        let mut found = page.found;
        found.extend(lint.duplicates(&page.elements, &page.ids, Severity::Warning));
        let ids = page.ids.iter().map(|(_, id)| *id);
        let anchors: HashSet<_> = ids.chain(page.names).collect();
        for (element, target) in page.links {
            // As browsers do: as it is written, then without the escapes.
            if !anchors.contains(target) && !anchors.contains(&*html::fragment(target)) {
                let node = page.elements[element as usize].0;
                let reason = Reason::NoAnchor(target.into());
                found.push((element, Found::new(node, Severity::Warning, reason)));
            }
        }
        found.sort_by_key(|(element, _)| *element);
        for (element, found) in found {
            lint.add(&page.elements, element, found);
        }
        lint
    }

    /// Whether there is a **Lint fix** for the **Problem** with this number.
    pub fn fix(&self, index: usize) -> Option<Fix> {
        match &self.found.get(index)?.message {
            Message::Other(reason) => Fix::of(reason),
            Message::Duplicate(..) => None,
        }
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
                has_fix: matches!(&found.message, Message::Other(reason) if Fix::of(reason).is_some()),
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
