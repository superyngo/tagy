//! The rules for Markdown: levels of headings, and links inside the document.

use super::{Element, Found, Lint};
use crate::reason::Reason;
use crate::snapshot::Severity;
use crate::syntax::{html, SourceFormat};
use crate::tree::node::{LeafKind, Node, NodeKind};
use crate::tree::project;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Walk<'a> {
    elements: Vec<Element>,
    found: Vec<(u32, Found)>,
    /// The level of the heading before.
    level: Option<usize>,
    /// How many headings have which name.
    names: HashMap<String, usize>,
    anchors: HashSet<String>,
    /// Which Element links to which place in the document.
    links: Vec<(u32, &'a str)>,
}

impl Lint {
    pub(super) fn of_markdown(nodes: &[Node]) -> Self {
        let mut walk = Walk::default();
        walk.siblings(nodes, None);
        let mut found = walk.found;
        for (element, target) in walk.links {
            if !walk.anchors.contains(&key(&html::fragment(target))) {
                let node = walk.elements[element as usize].0;
                let reason = Reason::NoHeading(target.into());
                found.push((element, Found::new(node, Severity::Warning, reason)));
            }
        }
        found.sort_by_key(|(element, _)| *element);
        let mut lint = Self::default();
        for (element, found) in found {
            lint.add(&walk.elements, element, found);
        }
        lint
    }
}

impl<'a> Walk<'a> {
    fn siblings(&mut self, nodes: &'a [Node], parent: Option<u32>) {
        for node in nodes {
            let NodeKind::Element {
                tag, attributes, ..
            } = &node.kind
            else {
                continue;
            };
            let element = self.elements.len() as u32;
            self.elements.push((node.id, parent));
            let value = |name: &str| {
                let found = attributes.iter().find(|(n, _)| n == name);
                found.map(|(_, value)| value.as_str())
            };
            match tag.as_str() {
                "heading" => {
                    let level = value("level").and_then(|level| level.parse().ok());
                    let level = level.expect("a heading has a level");
                    if let Some(before) = self.level.filter(|before| level > before + 1) {
                        let reason = Reason::HeadingSkips(level, before);
                        let found = Found::new(node.id, Severity::Info, reason);
                        self.found.push((element, found));
                    }
                    self.level = Some(level);
                    self.heading(node);
                }
                "link" => {
                    let target = value("destination").and_then(|to| to.strip_prefix('#'));
                    // The start of the page is always there.
                    let is_start = |to: &&str| to.is_empty() || to.eq_ignore_ascii_case("top");
                    if let Some(target) = target.filter(|target| !is_start(target)) {
                        self.links.push((element, target));
                    }
                }
                "html_block" | "html_inline" => {
                    for child in &node.children {
                        self.html(text_of(child).unwrap_or_default());
                    }
                }
                _ => {}
            }
            self.siblings(&node.children, Some(element));
        }
    }

    /// The anchor that GitHub gives a heading.
    fn heading(&mut self, node: &Node) {
        let mut text = String::new();
        words(&node.children, &mut text);
        let is_kept = |c: &char| !c.is_ascii() || c.is_ascii_alphanumeric() || " -_".contains(*c);
        let name: String = text.chars().filter(is_kept).collect();
        let name = key(&name.trim().replace(' ', "-"));
        let count = self.names.entry(name.clone()).or_default();
        self.anchors.insert(match *count {
            0 => name,
            count => format!("{name}-{count}"),
        });
        *count += 1;
    }

    /// The anchors in `text`, which is HTML.
    fn html(&mut self, text: &str) {
        if !text.contains('=') {
            return;
        }
        let Ok((nodes, _)) = project::read(text, SourceFormat::Html) else {
            return;
        };
        let mut rest: Vec<&Node> = nodes.iter().collect();
        while let Some(node) = rest.pop() {
            if let NodeKind::Element { attributes, .. } = &node.kind {
                let is_anchor =
                    |name: &str| ["id", "name"].iter().any(|n| name.eq_ignore_ascii_case(n));
                let named = attributes.iter().filter(|(name, _)| is_anchor(name));
                self.anchors.extend(named.map(|(_, value)| key(value)));
            }
            rest.extend(&node.children);
        }
    }
}

fn text_of(node: &Node) -> Option<&str> {
    match &node.kind {
        NodeKind::Leaf(LeafKind::Text { content, .. }) => Some(content),
        _ => None,
    }
}

/// What a reader sees of `nodes` as text.
fn words(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node.tag() {
            "" => {
                let mut rest = text_of(node).unwrap_or_default();
                // `&amp;` stands for a sign that no anchor has.
                while let Some((before, after)) = rest.split_once('&') {
                    out.push_str(before);
                    let end = after.find(|c: char| !c.is_ascii_alphanumeric());
                    rest = match end {
                        Some(end) if end > 0 && after[end..].starts_with(';') => &after[end + 1..],
                        _ => after,
                    };
                }
                out.push_str(rest);
            }
            "code" => node
                .children
                .iter()
                .filter_map(text_of)
                .for_each(|text| out.push_str(text)),
            "image" | "html_inline" | "footnote_reference" => {}
            _ => words(&node.children, out),
        }
    }
}

/// `name` for comparing: without case, and without the signs beyond ASCII that
/// are no letter, such as emoji. Of these GitHub keeps parts nobody sees.
fn key(name: &str) -> String {
    let is_kept = |c: &char| c.is_ascii() || c.is_alphanumeric();
    name.chars()
        .filter(is_kept)
        .flat_map(char::to_lowercase)
        .collect()
}
