//! What an edit does to a Markdown document. A block at the top level parses
//! alone as in its document, once the parser knows the definitions of the
//! others, so only the blocks around an edit are parsed again
//! (`docs/plan/2026-12-25-markdown-plan.md`, "What was measured").

use super::{assign_ids, document_order_ids, same_kind, spliced, Doc, Edit, Refusal, Run, Splice};
use crate::syntax::markdown::{self, Place};
use crate::tree::node::{DeclarationKind, LeafKind, Node, NodeKind};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Range;

/// What the Nodes in `run`, at the top level, are with `splices` made, which
/// are inside it.
pub(super) fn parse_run(doc: Doc, run: &Run, splices: &[Splice]) -> Vec<Node> {
    debug_assert!(run.parent_path.is_empty() && !run.tags_only);
    let Doc { text, nodes, .. } = doc;
    let range = span_of(doc, &run.range);
    let source = spliced(text, range.clone(), splices);
    let outside = || {
        nodes[..run.range.start]
            .iter()
            .chain(&nodes[run.range.end..])
    };
    let links = OnceCell::new();
    let link = |label: &str| {
        let links = links.get_or_init(|| {
            let mut links = HashMap::new();
            for definition in definitions(outside()) {
                if let Definition::Link(content) = definition {
                    if let Some((label, link)) = markdown::definition_of(content) {
                        links.entry(label).or_insert(link);
                    }
                }
            }
            links
        });
        links.get(&markdown::folded(label)).cloned()
    };
    let footnotes = match source.contains("[^") {
        true => {
            // One more than are used does no harm.
            let packed = |text: &str| markdown::folded(text).replace(' ', "");
            let source = packed(&source);
            let labels = definitions(outside()).into_iter();
            let labels = labels.filter_map(|definition| match definition {
                Definition::Footnote(label) => Some(label),
                Definition::Link(_) => None,
            });
            let is_used = |label: &&str| source.contains(&format!("[^{}]", packed(label)));
            labels.filter(is_used).collect()
        }
        false => Vec::new(),
    };
    let place = Place {
        is_start: range.start == 0,
        link: &link,
        footnotes,
    };
    let mut new = markdown::parse_at(&source, &place);
    new.iter_mut()
        .for_each(|node| node.shift(range.start as isize));
    new
}

/// The whole lines that the Nodes in `range` are on, and the blank ones
/// after them.
fn span_of(Doc { text, nodes, .. }: Doc, range: &Range<usize>) -> Range<usize> {
    let line_of = |node: &Node| markdown::line_start(text, node.span.start);
    let start = match range.start {
        0 => 0,
        start => line_of(&nodes[start]),
    };
    start..nodes.get(range.end).map_or(text.len(), line_of)
}

/// The blocks to parse again when `splices` are made, and what they become;
/// the ids are only placeholders.
pub(super) fn edit_run(doc: Doc, splices: &[Splice]) -> (Run, Vec<Node>) {
    let nodes = doc.nodes;
    let of = |range| Run {
        parent_path: Vec::new(),
        range,
        tags_only: false,
    };
    if let [first, .., last] | [first @ last] = splices {
        // With one block on either side, which tells whether the edit
        // reaches further.
        let start = nodes.partition_point(|node| node.span.end < first.range.start);
        let end = nodes.partition_point(|node| node.span.start <= last.range.end);
        let run = of(start.saturating_sub(1)..(end + 1).min(nodes.len()));
        if run.range != (0..nodes.len()) {
            let new = parse_run(doc, &run, splices);
            if keeps_front(doc.text, nodes, &run.range, &new, splices)
                && stays_inside(nodes, &run.range, &new, splices)
            {
                return (run, new);
            }
        }
    }
    let run = of(0..nodes.len());
    let new = parse_run(doc, &run, splices);
    (run, new)
}

/// Whether what `range` becomes cannot make the first line of the document
/// the start of its **Front matter**, or the end of it: another line, however
/// far away, decides that.
fn keeps_front(
    text: &str,
    nodes: &[Node],
    range: &Range<usize>,
    new: &[Node],
    splices: &[Splice],
) -> bool {
    let is_front = |node: Option<&Node>| {
        node.is_some_and(|node| {
            matches!(
                node.kind,
                NodeKind::Leaf(LeafKind::Declaration {
                    kind: DeclarationKind::YamlFrontMatter | DeclarationKind::TomlFrontMatter,
                    ..
                })
            )
        })
    };
    if range.start > 0 {
        return is_front(nodes.first()) || !markdown::opens_front_matter(text);
    }
    let end = nodes[range.end - 1].span.end;
    is_front(new.first()) || !markdown::opens_front_matter(&spliced(text, 0..end, splices))
}

/// Whether nothing outside `range` changes when its Nodes become `new`.
fn stays_inside(nodes: &[Node], range: &Range<usize>, new: &[Node], splices: &[Splice]) -> bool {
    let old = &nodes[range.clone()];
    let growth: isize = splices
        .iter()
        .map(|splice| splice.text.len() as isize - splice.range.len() as isize)
        .sum();
    let edges = [
        (range.start == 0, old.first(), new.first(), 0),
        (range.end == nodes.len(), old.last(), new.last(), growth),
    ];
    let keeps_edges = edges.into_iter().all(|(is_end, old, new, by)| {
        is_end || matches!((old, new), (Some(old), Some(new)) if is_same(old, new, by))
    });
    // A definition can change a link anywhere.
    let defined = definitions(new);
    keeps_edges && defined == definitions(old) && {
        let outside = || nodes[..range.start].iter().chain(&nodes[range.end..]);
        defined.is_empty() || {
            let here: Vec<_> = defined.iter().map(Definition::label).collect();
            let mut others = definitions(outside()).into_iter();
            others.all(|other| !here.contains(&other.label()))
        }
    }
}

fn is_same(old: &Node, new: &Node, by: isize) -> bool {
    old.span.start.wrapping_add_signed(by) == new.span.start
        && old.span.end.wrapping_add_signed(by) == new.span.end
        && same_kind(&old.kind, &new.kind).is_ok()
        && old.children.len() == new.children.len()
        && (old.children.iter().zip(&new.children)).all(|(old, new)| is_same(old, new, by))
}

#[derive(PartialEq)]
enum Definition<'a> {
    /// Its whole text.
    Link(&'a str),
    /// Its label.
    Footnote(&'a str),
}

impl Definition<'_> {
    fn label(&self) -> (bool, String) {
        match self {
            Self::Link(content) => (
                true,
                markdown::definition_of(content).map_or(String::new(), |(label, _)| label),
            ),
            Self::Footnote(label) => (false, markdown::folded(label)),
        }
    }
}

/// The definitions of links and footnotes in `nodes`, in document order.
fn definitions<'a>(nodes: impl IntoIterator<Item = &'a Node>) -> Vec<Definition<'a>> {
    fn walk<'a>(nodes: impl IntoIterator<Item = &'a Node>, out: &mut Vec<Definition<'a>>) {
        for node in nodes {
            match &node.kind {
                NodeKind::Leaf(LeafKind::Declaration {
                    kind: DeclarationKind::LinkDefinition,
                    content,
                    ..
                }) => out.push(Definition::Link(content)),
                NodeKind::Element {
                    tag, attributes, ..
                } if markdown::is_container(tag) => {
                    if let ("footnote_definition", [(_, label)]) = (&**tag, &attributes[..]) {
                        out.push(Definition::Footnote(label));
                    }
                    walk(&node.children, out);
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(nodes, &mut out);
    out
}

/// Works out an edit that changes no number of Nodes. `is_meant` gets each
/// Node before and after it, and says whether that is what was meant; `None`
/// where it is to stay the same.
pub(crate) fn apply(
    doc: Doc,
    splices: Vec<Splice>,
    is_meant: impl Fn(&Node, &Node) -> Option<bool>,
) -> Result<Edit, Refusal> {
    fn all(old: &[Node], new: &[Node], is_ok: &dyn Fn(&Node, &Node) -> bool) -> bool {
        old.len() == new.len()
            && (old.iter().zip(new))
                .all(|(old, new)| is_ok(old, new) && all(&old.children, &new.children, is_ok))
    }
    let (run, mut new) = edit_run(doc, &splices);
    let old = &doc.nodes[run.range.clone()];
    let is_ok = |old: &Node, new: &Node| {
        is_meant(old, new).unwrap_or_else(|| same_kind(&old.kind, &new.kind).is_ok())
    };
    if !all(old, &new, &is_ok) || !assign_ids(&mut new, &document_order_ids(old)) {
        return Err(doc.others_changed());
    }
    Ok(Edit {
        run,
        splices,
        nodes: new,
    })
}
