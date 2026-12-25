//! What an edit does to a Markdown document. A block at the top level parses
//! alone as in its document, once the parser knows the definitions of the
//! others, so only the blocks around an edit are parsed again
//! (`docs/plan/2026-12-25-markdown-plan.md`, "What was measured").

use super::{assign_ids, document_order_ids, same_kind, spliced, Doc, Edit, Refusal, Run, Splice};
use crate::syntax::markdown::{self, Place};
use crate::tree::node::{DeclarationKind, LeafKind, Node, NodeId, NodeKind};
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

/// What is meant to be among some siblings after an edit that changes which
/// Nodes there are.
#[derive(Debug)]
pub(crate) enum Want<'a> {
    /// This Node, with its id and those of all in it.
    Same(&'a Node),
    /// These texts, one after the other, as one.
    Joined(Vec<&'a Node>),
    /// This Element, with something else in it.
    Changed(&'a Node, Vec<Want<'a>>),
    /// A new Element.
    New(&'a str, Vec<Want<'a>>),
    /// New Nodes, one at least. Only once among siblings.
    Fresh,
    /// A new text of only blanks, or none.
    Blank,
}

/// The children `range` of the Node at `parent` become `want`.
#[derive(Debug)]
pub(crate) struct Change<'a> {
    pub parent: Vec<usize>,
    pub range: Range<usize>,
    pub want: Vec<Want<'a>>,
}

/// Works out an edit that changes which Nodes there are, in `changes`, and
/// nowhere else. Also gives the id of the first new Node, if there is one.
pub(crate) fn restructure<'a>(
    doc: Doc<'a>,
    mut splices: Vec<Splice>,
    mut changes: Vec<Change<'a>>,
    next_id: &mut u32,
) -> Result<(Edit, Option<NodeId>), Refusal> {
    splices.sort_by_key(|splice| (splice.range.start, splice.range.end));
    // What goes and what comes can want the same blank lines.
    if splices
        .windows(2)
        .any(|two| two[1].range.start < two[0].range.end)
    {
        return Err(doc.others_changed());
    }
    let (run, mut new) = edit_run(doc, &splices);
    let want = wanted(doc.nodes, run.range.clone(), &mut changes, &mut Vec::new());
    let mut fit = Fit {
        next_id,
        first: None,
    };
    if !changes.iter().all(|change| change.want.is_empty()) || !fit.siblings(&want, &mut new) {
        return Err(doc.others_changed());
    }
    let first = fit.first;
    Ok((
        Edit {
            run,
            splices,
            nodes: new,
        },
        first,
    ))
}

/// What is wanted of the siblings `range` of `nodes`, which are at `path`.
/// Takes it out of `changes`.
fn wanted<'a>(
    nodes: &'a [Node],
    range: Range<usize>,
    changes: &mut [Change<'a>],
    path: &mut Vec<usize>,
) -> Vec<Want<'a>> {
    let mut out = Vec::new();
    let mut index = range.start;
    let mut done = vec![false; changes.len()];
    loop {
        let here = (0..changes.len()).find(|&at| {
            !done[at] && changes[at].parent == *path && changes[at].range.start == index
        });
        if let Some(at) = here {
            done[at] = true;
            out.append(&mut changes[at].want);
            index = changes[at].range.end;
            continue;
        }
        if index >= range.end {
            break;
        }
        let node = &nodes[index];
        path.push(index);
        out.push(match changes.iter().any(|c| c.parent.starts_with(path)) {
            true => {
                let children = 0..node.children.len();
                Want::Changed(node, wanted(&node.children, children, changes, path))
            }
            false => Want::Same(node),
        });
        path.pop();
        index += 1;
    }
    // Texts that come to touch are one.
    let mut joined: Vec<Want> = Vec::with_capacity(out.len());
    for want in out {
        let text = match &want {
            Want::Same(node) if is_text(node) => *node,
            _ => {
                joined.push(want);
                continue;
            }
        };
        match joined.last_mut() {
            Some(Want::Joined(texts)) => texts.push(text),
            Some(last @ Want::Same(_)) => match last {
                Want::Same(before) if is_text(before) => *last = Want::Joined(vec![before, text]),
                _ => joined.push(want),
            },
            _ => joined.push(want),
        }
    }
    joined
}

fn is_text(node: &Node) -> bool {
    super::plain_text_content(&node.kind).is_some()
}

/// Compares what an edit gave with what was wanted, and gives out the ids.
struct Fit<'a> {
    next_id: &'a mut u32,
    /// The first new Node.
    first: Option<NodeId>,
}

impl Fit<'_> {
    fn siblings(&mut self, want: &[Want], new: &mut [Node]) -> bool {
        let fresh = want.iter().position(|want| matches!(want, Want::Fresh));
        let (before, after) = match fresh {
            Some(at) => (&want[..at], &want[at + 1..]),
            None => (want, &want[want.len()..]),
        };
        let (mut start, mut end) = (0, new.len());
        for want in before {
            match self.one(want, new[start..end].first_mut()) {
                Some(taken) => start += usize::from(taken),
                None => return false,
            }
        }
        for want in after.iter().rev() {
            match self.one(want, new[start..end].last_mut()) {
                Some(taken) => end -= usize::from(taken),
                None => return false,
            }
        }
        if fresh.is_none() {
            return start == end;
        }
        for node in &mut new[start..end] {
            super::give_new_ids(node, self.next_id);
            self.first.get_or_insert(node.id);
        }
        start < end
    }

    /// Whether `new` is what is wanted: `Some(false)` when nothing is there
    /// and nothing has to be. White space at the end of a line can go.
    fn one(&mut self, want: &Want, new: Option<&mut Node>) -> Option<bool> {
        let blank = new
            .as_ref()
            .is_some_and(|node| is_text(node) && words(&[node]).next().is_none());
        match (want, new) {
            (Want::Blank, Some(new)) if blank => {
                new.id = super::new_id(self.next_id);
                Some(true)
            }
            (Want::Blank, _) => Some(false),
            (Want::Same(old), Some(new)) if is_text(old) && is_text(new) => {
                self.text(&[old], new).then_some(true)
            }
            (Want::Joined(old), Some(new)) if is_text(new) => self.text(old, new).then_some(true),
            (Want::Same(old), _) if is_text(old) => words(&[old]).next().is_none().then_some(false),
            (Want::Joined(old), _) => words(old).next().is_none().then_some(false),
            (Want::Same(old), Some(new)) => self.same(old, new).then_some(true),
            (Want::Changed(old, children), Some(new)) => {
                (is_same_kind(old, new) && self.inside(old, children, new)).then(|| {
                    new.id = old.id;
                    true
                })
            }
            (Want::New(tag, children), Some(new)) if new.tag() == *tag => {
                new.id = super::new_id(self.next_id);
                self.first.get_or_insert(new.id);
                self.siblings(children, &mut new.children).then_some(true)
            }
            _ => None,
        }
    }

    fn text(&mut self, old: &[&Node], new: &mut Node) -> bool {
        let written = old.iter().find(|node| words(&[node]).next().is_some());
        new.id = written.unwrap_or(&old[0]).id;
        words(old).eq(words(&[new]))
    }

    fn same(&mut self, old: &Node, new: &mut Node) -> bool {
        fn is_equal(old: &Node, new: &Node) -> bool {
            same_kind(&old.kind, &new.kind).is_ok()
                && old.children.len() == new.children.len()
                && (old.children.iter().zip(&new.children)).all(|(old, new)| is_equal(old, new))
        }
        if is_equal(old, new) {
            let ids = document_order_ids(std::slice::from_ref(old));
            return assign_ids(std::slice::from_mut(new), &ids);
        }
        let children: Vec<_> = old.children.iter().map(Want::Same).collect();
        let is_same = old.tag() == "item" && is_same_kind(old, new);
        new.id = old.id;
        is_same && self.inside(old, &children, new)
    }

    /// Whether `want` is in `new`, which was `old`. An item has a paragraph
    /// around its text or none, depending on the blank lines in its list.
    fn inside(&mut self, old: &Node, want: &[Want], new: &mut Node) -> bool {
        let first = self.first;
        if self.siblings(want, &mut new.children) {
            return true;
        }
        if old.tag() != "item" {
            return false;
        }
        self.first = first;
        let is_paragraph = |node: &Node| node.tag() == "paragraph";
        let mut paragraphs = Vec::new();
        let mut flat = Vec::new();
        for want in want {
            match want {
                Want::Same(node) if is_paragraph(node) => {
                    paragraphs.push(*node);
                    flat.extend(node.children.iter().map(Want::Same));
                }
                Want::Same(node) => flat.push(Want::Same(node)),
                Want::Fresh => flat.push(Want::Fresh),
                // Only what stands beside the change is put in another way.
                _ => return false,
            }
        }
        // Where in `lines` each paragraph starts, and how much is in it.
        let mut shells = Vec::new();
        let mut lines = Vec::new();
        for mut node in std::mem::take(&mut new.children) {
            if is_paragraph(&node) {
                let children = std::mem::take(&mut node.children);
                shells.push((node, lines.len(), children.len()));
                lines.extend(children);
            } else {
                lines.push(node);
            }
        }
        if !self.siblings(&flat, &mut lines) {
            return false;
        }
        let mut lines = lines.into_iter();
        let mut at = 0;
        for (mut shell, start, count) in shells {
            new.children.extend(lines.by_ref().take(start - at));
            shell.children = lines.by_ref().take(count).collect();
            at = start + count;
            let inner = shell.children[0].id;
            let old = paragraphs
                .iter()
                .find(|old| old.children.first().is_some_and(|child| child.id == inner));
            shell.id = old.map_or_else(|| super::new_id(self.next_id), |old| old.id);
            if self.first == Some(inner) {
                self.first = Some(shell.id);
            }
            new.children.push(shell);
        }
        new.children.extend(lines);
        true
    }
}

/// `same_kind`, but blank lines in a list can come and go.
fn is_same_kind(old: &Node, new: &Node) -> bool {
    let others = |node: &Node| match &node.kind {
        NodeKind::Element { attributes, .. } => {
            let others = attributes.iter().filter(|(name, _)| name != "tight");
            others.cloned().collect()
        }
        NodeKind::Leaf(_) => Vec::new(),
    };
    match old.tag() {
        "" => same_kind(&old.kind, &new.kind).is_ok(),
        tag => tag == new.tag() && others(old) == others(new),
    }
}

/// All but the white space of `texts`.
fn words<'a>(texts: &'a [&Node]) -> impl Iterator<Item = char> + 'a {
    texts
        .iter()
        .flat_map(|node| {
            super::plain_text_content(&node.kind)
                .unwrap_or_default()
                .chars()
        })
        .filter(|c| !c.is_whitespace())
}
