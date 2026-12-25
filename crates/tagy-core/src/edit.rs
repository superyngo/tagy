//! The Edit pipeline mechanism (§Edit pipeline): works out what one or more
//! text replacements do to the tree, by parsing only the [`Run`] of siblings
//! they touch. The result is an [`Edit`] that nothing has seen yet, or a
//! [`Refusal`]; [`put`] then changes the text and the tree in place.
//!
//! A run can be parsed alone because XML content between two pieces of
//! markup parses the same wherever it stands. Outside the root Element that
//! is not so, and there the run is the whole document. So it is for a run
//! that does not parse: the whole text then gives the reason. In HTML it is
//! never so: a run is parsed as what stands at its place, and an edit after
//! which the Nodes around the run would be others is refused.
//!
//! No **Intent**-specific knowledge lives here (§Testing Decisions: "a good
//! test drives the Session only") — each mutating **Intent** in `session.rs`
//! builds its own replacement(s) and shape check and calls [`apply`] or
//! [`apply_structural`].

pub(crate) mod markdown;

use crate::format::with_line_ends;
use crate::history::{text_change, Change};
use crate::reason::Reason;
use crate::syntax::{html, xml, SourceFormat, SyntaxNode};
use crate::tree::node::{LeafKind, Node, NodeId, NodeKind};
use crate::tree::project;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;

/// Why an edit was refused (§Edit pipeline: "refused with a reason").
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Refusal {
    pub reason: Reason,
}

/// The document an edit is worked out on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Doc<'a> {
    pub text: &'a str,
    pub nodes: &'a [Node],
    pub format: SourceFormat,
}

impl Doc<'_> {
    /// The refusal when the text parses, yet a Node beside the edit is not
    /// what it was.
    pub fn others_changed(self) -> Refusal {
        match self.format {
            // Two texts that now touch have become one.
            SourceFormat::Xml => joins_texts(),
            SourceFormat::Html => Refusal {
                reason: Reason::ChangesAround,
            },
            SourceFormat::Markdown => Refusal {
                reason: Reason::OtherMarkdown,
            },
        }
    }
}

/// One text replacement, by its place before the edit.
#[derive(Debug)]
pub(crate) struct Splice {
    pub range: Range<usize>,
    pub text: String,
}

impl Splice {
    /// Where its text ends, when it is the first one made.
    pub fn end(&self) -> usize {
        self.range.start + self.text.len()
    }
}

/// The siblings an edit replaces: `range` among the children at
/// `parent_path`.
#[derive(Debug, Clone)]
pub(crate) struct Run {
    pub parent_path: Vec<usize>,
    pub range: Range<usize>,
    /// Only the tags of the one Element in `range` change: its children are
    /// not parsed again.
    pub tags_only: bool,
}

/// An edit worked out but not made.
#[derive(Debug)]
pub(crate) struct Edit {
    pub run: Run,
    /// In source order.
    pub splices: Vec<Splice>,
    /// What takes the run's place, ids and spans as they are after the edit.
    /// Without its children when the run is `tags_only`.
    pub nodes: Vec<Node>,
}

/// Works out an edit of the content of the Node at `path`, or of its tags.
/// Such an edit never changes the number of Nodes, so each new Node takes
/// the id of the old one at its place in document order (§Node identity) —
/// refused when the count differs. `allow` then gets the Node's old and new
/// kind, and returns `Err` with a reason if the edit produced something the
/// caller's Intent does not accept; no other Node may have changed.
pub(crate) fn apply(
    doc: Doc,
    path: &[usize],
    tags_only: bool,
    splices: Vec<Splice>,
    allow: impl Fn(&NodeKind, &NodeKind) -> Result<(), Reason>,
) -> Result<Edit, Refusal> {
    let (&index, parent_path) = path.split_last().expect("a path to a Node is never empty");
    let run = Run {
        parent_path: parent_path.to_vec(),
        range: if parent_path.is_empty() && !tags_only {
            0..doc.nodes.len()
        } else {
            index..index + 1
        },
        tags_only,
    };
    let old = &children_at(doc.nodes, parent_path)[run.range.clone()];
    let target = node_at(doc.nodes, path);
    let mut new = parse_run(doc, &run, &splices)?;
    let checked = if tags_only {
        allow(&target.kind, &new[0].kind)
    } else if assign_ids(&mut new, &document_order_ids(old)) {
        assert_same_shape_except(old, &new, target.id, &allow)
    } else {
        Err(Reason::OtherNodes)
    };
    checked.map_err(|reason| match (doc.format, reason) {
        (SourceFormat::Html, Reason::Internal(_)) => doc.others_changed(),
        (_, reason) => Refusal { reason },
    })?;
    Ok(Edit {
        run,
        splices,
        nodes: new,
    })
}

/// What `run` parses to with `splices` made: spans as they are after the
/// edit, ids only placeholders (except for `tags_only`).
pub(crate) fn parse_run(doc: Doc, run: &Run, splices: &[Splice]) -> Result<Vec<Node>, Refusal> {
    if doc.format == SourceFormat::Markdown {
        return Ok(markdown::parse_run(doc, run, splices));
    }
    let whole = || reparse(&spliced(doc.text, 0..doc.text.len(), splices), doc.format);
    if run.parent_path.is_empty() && !run.tags_only {
        return whole();
    }
    parse_part(doc, run, splices).ok_or_else(|| {
        let error = match doc.format {
            SourceFormat::Xml => whole().err(),
            _ => None,
        };
        error.unwrap_or_else(|| doc.others_changed())
    })
}

/// Like [`parse_run`], for a run inside the root Element or `tags_only`.
/// `None` when it cannot be parsed alone.
fn parse_part(doc: Doc, run: &Run, splices: &[Splice]) -> Option<Vec<Node>> {
    let Doc { text, nodes, .. } = doc;
    let old = &children_at(nodes, &run.parent_path)[run.range.clone()];
    // The text to parse is in two pieces when children between them are
    // left out.
    let (first, second) = match old {
        [node] if run.tags_only => tag_spans(node),
        _ => (span_of(nodes, run), 0..0),
    };
    // An edit outside its run would change bytes the tree knows nothing of.
    let inside = splices
        .iter()
        .all(|splice| within(&first, splice) || within(&second, splice));
    if !inside {
        return None;
    }
    let source = spliced(text, first.clone(), splices);
    let close = match run.tags_only {
        true => spliced(text, second.clone(), splices),
        false => String::new(),
    };
    let mut new = match doc.format {
        SourceFormat::Xml => {
            // `<_>` takes the place of the Element at `parent_path`.
            let max_depth = xml::MAX_DEPTH + 1 - run.parent_path.len();
            parse_xml_content(&format!("{source}{close}"), max_depth)?
        }
        SourceFormat::Html => {
            let around = tags_at(nodes, &run.parent_path);
            let siblings = children_at(nodes, &run.parent_path);
            // An end tag that closes nothing can be between.
            let before = (last_in(siblings, run.range.start))
                .filter(|node| !run.tags_only && node.span.end == first.start);
            if first.start == text.len() && before.is_some_and(is_unended) {
                return None;
            }
            let green = match (run.tags_only, old) {
                (true, [node]) => html::parse_tags(&source, &close, tag(node), &around)?,
                _ => html::parse_at(
                    &source,
                    &html::Place {
                        around,
                        open_before: left_open(siblings, run.range.start),
                        follows_text: before
                            .is_some_and(|node| plain_text_content(&node.kind).is_some()),
                        open_after: left_open(siblings, run.range.end),
                        after: &text[first.end..],
                    },
                )?,
            };
            project::project(&SyntaxNode::new_root(green), doc.format).0
        }
        SourceFormat::Markdown => unreachable!("it has its own way: `markdown::parse_run`"),
    };
    for node in &mut new {
        node.shift(first.start as isize);
    }
    if preserves_space(nodes, &run.parent_path) {
        project::mark_space(&mut new, true);
    }
    if run.tags_only {
        new[0].id = old[0].id;
        new[0].shift_end(second.start as isize - first.end as isize);
    }
    Some(new)
}

/// The Node right before the sibling at `index`: also the last one in an
/// Element without an end tag.
fn last_in(siblings: &[Node], index: usize) -> Option<&Node> {
    let mut last = siblings[..index].last()?;
    while let (true, Some(node)) = (is_left_open(last), last.children.last()) {
        last = node;
    }
    Some(last)
}

/// Whether it is an Element without an end tag that could have one.
pub(crate) fn is_left_open(node: &Node) -> bool {
    matches!(
        node.kind,
        NodeKind::Element {
            close_tag_name_span: None,
            empty: false,
            ..
        }
    )
}

/// Whether `node`, the last of the file, would go on if the file did.
pub(crate) fn is_unended(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Leaf(
            LeafKind::Comment { span, .. }
            | LeafKind::Declaration { span, .. }
            | LeafKind::Text {
                cdata: true, span, ..
            },
        ) => span.end == node.span.end,
        // It can end in the start of a tag.
        NodeKind::Leaf(LeafKind::Text {
            cdata: false,
            content,
            ..
        }) => html::is_cut_off(content),
        NodeKind::Element { .. } => false,
    }
}

/// The part of the text where `run`, which is inside an Element, stands: up
/// to the siblings beside it, as an HTML end tag that closes nothing is there
/// without a Node.
fn span_of(nodes: &[Node], run: &Run) -> Range<usize> {
    let siblings = children_at(nodes, &run.parent_path);
    let (open, close) = tag_spans(node_at(nodes, &run.parent_path));
    let before = run.range.start.checked_sub(1).map(|i| &siblings[i]);
    let after = siblings.get(run.range.end);
    before.map_or(open.end, |node| node.span.end)..after.map_or(close.start, |node| node.span.start)
}

/// What `text` is among the children of an Element, with its places in it.
fn parse_xml_content(text: &str, max_depth: usize) -> Option<Vec<Node>> {
    const OPEN: &str = "<_>";
    let result = xml::parse_within(&format!("{OPEN}{text}</_>"), max_depth);
    if result.error.is_some() {
        return None;
    }
    let root = SyntaxNode::new_root(result.green);
    let mut parsed = project::project(&root, SourceFormat::Xml).0;
    let mut nodes = parsed.remove(0).children;
    for node in &mut nodes {
        node.shift(-(OPEN.len() as isize));
    }
    Some(nodes)
}

fn tag(node: &Node) -> &str {
    match &node.kind {
        NodeKind::Element { tag, .. } => tag,
        NodeKind::Leaf(_) => "",
    }
}

/// The tags on the way to `path`, that of its Node included.
fn tags_at<'a>(mut nodes: &'a [Node], path: &[usize]) -> Vec<&'a str> {
    let tags = path.iter().map(|&index| {
        let node = &nodes[index];
        nodes = &node.children;
        tag(node)
    });
    tags.collect()
}

/// The tags of the Elements without an end tag that are open right before
/// the sibling at `index`.
fn left_open(siblings: &[Node], index: usize) -> Vec<&str> {
    let mut siblings = &siblings[..index];
    let mut open = Vec::new();
    while let Some(node) = siblings.last().filter(|node| is_left_open(node)) {
        open.push(tag(node));
        siblings = &node.children;
    }
    open
}

/// Works out what it does to the tree when `text` becomes `new_text`, which
/// can be any text. Only the smallest part around the difference is parsed,
/// if that is enough. `None` when the texts are the same.
pub(crate) fn apply_text(
    doc: Doc,
    new_text: &str,
    next_id: &mut u32,
) -> Result<Option<Edit>, xml::XmlError> {
    let Doc { text, nodes, .. } = doc;
    let change = from_tag(text, text_change(text, new_text));
    if change.old.is_empty() && change.new.is_empty() {
        return Ok(None);
    }
    let changed = change.at..change.at + change.old.len();
    let splices = vec![Splice {
        range: changed.clone(),
        text: change.new,
    }];
    if doc.format == SourceFormat::Markdown {
        let (run, mut new) = markdown::edit_run(doc, &splices);
        let old = &nodes[run.range.clone()];
        match_ids((text, old), (new_text, &mut new), next_id);
        return Ok(Some(Edit {
            run,
            splices,
            nodes: new,
        }));
    }
    let (parent_path, around) = run_around(nodes, &changed);
    if let [node] = &children_at(nodes, &parent_path)[around.clone()] {
        if let Some((run, new)) = parse_open_tag(doc, (&parent_path, around.start), &splices) {
            debug_assert_eq!(new.id, node.id);
            return Ok(Some(Edit {
                run,
                splices,
                nodes: vec![new],
            }));
        }
    }
    let mut run = Run {
        parent_path,
        range: around,
        tags_only: false,
    };
    let part = (!run.parent_path.is_empty())
        .then(|| parse_part(doc, &run, &splices))
        .flatten();
    let mut new = match part {
        Some(new) => new,
        None => {
            run = Run {
                parent_path: Vec::new(),
                range: 0..nodes.len(),
                tags_only: false,
            };
            project::read(new_text, doc.format)?.0
        }
    };
    let old = &children_at(nodes, &run.parent_path)[run.range.clone()];
    match_ids((text, old), (new_text, &mut new), next_id);
    Ok(Some(Edit {
        run,
        splices,
        nodes: new,
    }))
}

/// The same `change` of `text`, starting with a tag if it can. Typing `<a/>`
/// before `</r>` compares as `a/><` after its `<`, inside the end tag.
fn from_tag(text: &str, mut change: Change<String>) -> Change<String> {
    let moved = match (change.old.is_empty(), change.new.is_empty()) {
        (true, false) => &mut change.new,
        (false, true) => &mut change.old,
        _ => return change,
    };
    if !moved.starts_with('<') {
        let same = (text[..change.at].bytes().rev())
            .zip(moved.bytes().rev())
            .take_while(|(before, last)| before == last);
        if let Some(back) = same.map(|(byte, _)| byte).position(|byte| byte == b'<') {
            let back = back + 1;
            change.at -= back;
            let tail = moved.split_off(moved.len() - back);
            moved.insert_str(0, &tail);
        }
    }
    change
}

/// The innermost siblings that `changed` touches, as their parent's path and
/// their range.
fn run_around(nodes: &[Node], changed: &Range<usize>) -> (Vec<usize>, Range<usize>) {
    let mut path = Vec::new();
    let mut siblings = nodes;
    loop {
        let start = siblings.partition_point(|node| node.span.end < changed.start);
        let end = siblings.partition_point(|node| node.span.start <= changed.end);
        // Two siblings can both touch the change; it is inside one at most.
        let inside = (start..end).find(|&index| {
            let node = &siblings[index];
            matches!(node.kind, NodeKind::Element { empty: false, .. }) && {
                let (open, close) = tag_spans(node);
                open.end <= changed.start && changed.end <= close.start
            }
        });
        let Some(index) = inside else {
            // Markup that only touches the change stays as it is; plain text
            // beside it can grow.
            let is_text = |i: usize| plain_text_content(&siblings[i].kind).is_some();
            let (mut start, mut end) = (start, end);
            if start < end && !is_text(start) && siblings[start].span.end == changed.start {
                start += 1;
            }
            if start < end && !is_text(end - 1) && siblings[end - 1].span.start == changed.end {
                end -= 1;
            }
            start -= usize::from(start > 0 && is_text(start - 1));
            end += usize::from(end < siblings.len() && is_text(end));
            return (path, start..end);
        };
        path.push(index);
        siblings = &siblings[index].children;
    }
}

/// The Element at `place` with `splices` made, when they only change its
/// open tag: its children need no parsing, however many there are.
fn parse_open_tag(
    doc: Doc,
    (parent_path, index): (&[usize], usize),
    splices: &[Splice],
) -> Option<(Run, Node)> {
    let node = &children_at(doc.nodes, parent_path)[index];
    if !matches!(node.kind, NodeKind::Element { empty: false, .. }) {
        return None;
    }
    let open = tag_spans(node).0;
    let changed = &splices[0].range;
    if changed.start <= open.start || open.end <= changed.end {
        return None;
    }
    let run = Run {
        parent_path: parent_path.to_vec(),
        range: index..index + 1,
        tags_only: true,
    };
    let mut new = parse_part(doc, &run, splices)?;
    let growth = splices[0].text.len() as isize - changed.len() as isize;
    let same_end = |new: &Node| tag_spans(new).0.end as isize == open.end as isize + growth;
    // What was typed can also end the tag and go on after it.
    let same_end =
        |new: &Node| same_end(new) && matches!(new.kind, NodeKind::Element { empty: false, .. });
    (new.len() == 1 && new[0].children.is_empty() && same_end(&new[0]))
        .then(|| (run, new.remove(0)))
}

/// Gives freshly parsed `new` its ids. A Node with the same source text as
/// one of `old` is that one, wherever it now stands among them. An Element
/// that differs is still the one with the same open tag, or else the same
/// tag, and its children are matched in turn. Every other Node is new.
fn match_ids(
    (old_text, old): (&str, &[Node]),
    (new_text, new): (&str, &mut [Node]),
    next_id: &mut u32,
) {
    let pairs = pairs((old_text, old), (new_text, new));
    for (node, pair) in new.iter_mut().zip(pairs) {
        match pair {
            None => give_new_ids(node, next_id),
            // In Markdown the same text can be another Node, as `[a]` without
            // its definition.
            Some(Pair { index, same: true })
                if assign_ids(
                    std::slice::from_mut(node),
                    &document_order_ids(std::slice::from_ref(&old[index])),
                ) => {}
            Some(Pair { index, .. }) => {
                node.id = old[index].id;
                let old = &old[index].children;
                match_ids((old_text, old), (new_text, &mut node.children), next_id);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Pair {
    /// Which of the old siblings it is.
    index: usize,
    /// Whether their whole text is the same.
    same: bool,
}

fn pairs((old_text, old): (&str, &[Node]), (new_text, new): (&str, &[Node])) -> Vec<Option<Pair>> {
    let old_source = |index: usize| &old_text[old[index].span.clone()];
    let new_source = |index: usize| &new_text[new[index].span.clone()];
    let most = old.len().min(new.len());
    let start = (0..most)
        .take_while(|&i| old_source(i) == new_source(i))
        .count();
    let end = (1..=most - start)
        .take_while(|&i| old_source(old.len() - i) == new_source(new.len() - i))
        .count();
    let mut pairs = vec![None; new.len()];
    for (index, pair) in pairs.iter_mut().enumerate().take(start) {
        *pair = Some(Pair { index, same: true });
    }
    for back in 1..=end {
        pairs[new.len() - back] = Some(Pair {
            index: old.len() - back,
            same: true,
        });
    }
    // What is left, by its text, then by its open tag, then by its tag only.
    let mut left: Vec<usize> = (start..old.len() - end).collect();
    for by in [By::Text, By::OpenTag, By::Tag] {
        let mut waiting: HashMap<&str, VecDeque<usize>> = HashMap::new();
        for &index in &left {
            if let Some(key) = by.key(old_text, &old[index]) {
                waiting.entry(key).or_default().push_back(index);
            }
        }
        let mut taken = HashSet::new();
        for index in start..new.len() - end {
            if pairs[index].is_some() {
                continue;
            }
            let key = by.key(new_text, &new[index]);
            let found = key.and_then(|key| waiting.get_mut(key)?.pop_front());
            if let Some(found) = found {
                taken.insert(found);
                pairs[index] = Some(Pair {
                    index: found,
                    same: matches!(by, By::Text),
                });
            }
        }
        left.retain(|index| !taken.contains(index));
    }
    pairs
}

enum By {
    Text,
    OpenTag,
    Tag,
}

impl By {
    fn key<'a>(&self, text: &'a str, node: &'a Node) -> Option<&'a str> {
        match (self, &node.kind) {
            (By::Text, _) => Some(&text[node.span.clone()]),
            (By::OpenTag, NodeKind::Element { open_tag_span, .. }) => {
                // Many tags of Markdown are written nowhere.
                Some(&text[open_tag_span.clone()]).filter(|tag| !tag.is_empty())
            }
            (By::Tag, NodeKind::Element { tag, .. }) => Some(tag),
            (_, NodeKind::Leaf(_)) => None,
        }
    }
}

fn new_id(next_id: &mut u32) -> NodeId {
    let id = NodeId::new(*next_id);
    *next_id += 1;
    id
}

fn give_new_ids(node: &mut Node, next_id: &mut u32) {
    node.id = new_id(next_id);
    for child in &mut node.children {
        give_new_ids(child, next_id);
    }
}

/// Where an Element's open tag is, and its close tag: empty, right after the
/// open one, when it has none.
pub(crate) fn tag_spans(node: &Node) -> (Range<usize>, Range<usize>) {
    let NodeKind::Element {
        open_tag_span,
        close_tag_name_span,
        ..
    } = &node.kind
    else {
        unreachable!("only an Element has tags");
    };
    let close = match close_tag_name_span {
        // `</` stands right before the name.
        Some(name) => name.start - 2..node.span.end,
        None => node.span.end..node.span.end,
    };
    (open_tag_span.clone(), close)
}

fn within(range: &Range<usize>, splice: &Splice) -> bool {
    range.start <= splice.range.start && splice.range.end <= range.end
}

/// `text[range]` with the `splices` that fall in it made.
fn spliced(text: &str, range: Range<usize>, splices: &[Splice]) -> String {
    let mut out = String::with_capacity(range.len());
    let mut from = range.start;
    for splice in splices {
        if within(&range, splice) {
            out.push_str(&text[from..splice.range.start]);
            out.push_str(&splice.text);
            from = splice.range.end;
        }
    }
    out.push_str(&text[from..range.end]);
    out
}

/// Makes an edit: replaces the text and the run, and moves everything after
/// them. Whether it changed what white space is inside an Element whose
/// children it did not replace.
pub(crate) fn put(
    text: &mut String,
    nodes: &mut Vec<Node>,
    run: &Run,
    splices: &[Splice],
    mut new: Vec<Node>,
) -> bool {
    let around = preserves_space(nodes, &run.parent_path);
    let mut respaced = false;
    let mut growth = 0;
    for splice in splices.iter().rev() {
        growth += splice.text.len() as isize - splice.range.len() as isize;
        text.replace_range(splice.range.clone(), &splice.text);
    }
    let shift_all = |nodes: &mut [Node], by: isize| {
        if by != 0 {
            nodes.iter_mut().for_each(|node| node.shift(by));
        }
    };
    let mut siblings = nodes;
    for &index in &run.parent_path {
        shift_all(&mut siblings[index + 1..], growth);
        siblings[index].shift_end(growth);
        siblings = &mut siblings[index].children;
    }
    shift_all(&mut siblings[run.range.end..], growth);
    if run.tags_only {
        let old = &mut siblings[run.range.start];
        let by = tag_spans(&new[0]).0.end as isize - tag_spans(old).0.end as isize;
        new[0].children = std::mem::take(&mut old.children);
        shift_all(&mut new[0].children, by);
        let inside = project::preserves_space(&new[0], around);
        respaced = inside != project::preserves_space(old, around);
        if respaced {
            project::mark_space(&mut new[0].children, inside);
        }
    }
    siblings.splice(run.range.clone(), new);
    respaced
}

/// Parses and projects `text`; the ids are only placeholders. The refusal
/// leaves out the place: the user typed a part, not this whole text.
pub(crate) fn reparse(text: &str, format: SourceFormat) -> Result<Vec<Node>, Refusal> {
    match project::read(text, format) {
        Ok((nodes, _)) => Ok(nodes),
        Err(error) => Err(Refusal {
            reason: error.reason,
        }),
    }
}

/// Whether `nodes` are what `text` parses to, places included, and no two
/// share an id. A debug build asks after every edit: a place that is off
/// would make a later edit change the wrong bytes.
pub(crate) fn matches_text(doc: Doc) -> bool {
    let Doc {
        text,
        nodes,
        format,
    } = doc;
    fn same(a: &[Node], b: &[Node]) -> bool {
        a.len() == b.len()
            && a.iter().zip(b).all(|(a, b)| {
                a.span == b.span && a.kind == b.kind && same(&a.children, &b.children)
            })
    }
    let ids = document_order_ids(nodes);
    let distinct: std::collections::HashSet<_> = ids.iter().collect();
    distinct.len() == ids.len() && reparse(text, format).is_ok_and(|fresh| same(nodes, &fresh))
}

/// Every id in `nodes`, in document order.
pub(crate) fn document_order_ids(nodes: &[Node]) -> Vec<NodeId> {
    fn walk(nodes: &[Node], out: &mut Vec<NodeId>) {
        for node in nodes {
            out.push(node.id);
            walk(&node.children, out);
        }
    }
    let mut out = Vec::new();
    walk(nodes, &mut out);
    out
}

/// Gives freshly projected `nodes` the ids in `ids`, in document order.
/// `false` when the counts differ, leaving `nodes` half assigned.
pub(crate) fn assign_ids(nodes: &mut [Node], ids: &[NodeId]) -> bool {
    fn walk(nodes: &mut [Node], ids: &mut std::slice::Iter<NodeId>) -> bool {
        nodes.iter_mut().all(|node| {
            let Some(&id) = ids.next() else {
                return false;
            };
            node.id = id;
            walk(&mut node.children, ids)
        })
    }
    let mut ids = ids.iter();
    walk(nodes, &mut ids) && ids.next().is_none()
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
    allow: &dyn Fn(&NodeKind, &NodeKind) -> Result<(), Reason>,
) -> Result<(), Reason> {
    if old.len() != new.len() {
        return Err(Reason::Internal(
            "the edit changed the number of sibling Nodes".into(),
        ));
    }
    for (o, n) in old.iter().zip(new.iter()) {
        if o.id != n.id {
            return Err(Reason::Internal(
                "the edit changed Node order or identity".into(),
            ));
        }
        if o.id == target {
            allow(&o.kind, &n.kind)?;
        } else {
            same_kind(&o.kind, &n.kind).map_err(Reason::Internal)?;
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

/// `same_kind`, also when lines end in another way.
fn same_but_line_ends(old: &NodeKind, new: &NodeKind) -> bool {
    let unix = |text: &str| with_line_ends(text, "\n");
    let as_unix = |kind: &NodeKind| {
        let mut kind = kind.clone();
        match &mut kind {
            NodeKind::Element { attributes, .. } => {
                for (_, value) in attributes {
                    *value = unix(value);
                }
            }
            NodeKind::Leaf(
                LeafKind::Text { content, .. }
                | LeafKind::Comment { content, .. }
                | LeafKind::Declaration { content, .. },
            ) => *content = unix(content),
        }
        kind
    };
    same_kind(&as_unix(old), &as_unix(new)).is_ok()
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

/// Finds `id`'s path from the root Node list: the sequence of child
/// indices to follow — `path[..path.len() - 1]` reaches its parent's
/// children (empty for a top-level Node), `path[path.len() - 1]` is its own
/// index there. `None` if no Node has that id.
pub(crate) fn locate(nodes: &[Node], id: NodeId) -> Option<Vec<usize>> {
    for (i, n) in nodes.iter().enumerate() {
        if n.id == id {
            return Some(vec![i]);
        }
        if let Some(mut rest) = locate(&n.children, id) {
            let mut path = vec![i];
            path.append(&mut rest);
            return Some(path);
        }
    }
    None
}

/// The innermost Node that `offset` is in. Between two Nodes it is the
/// second.
pub(crate) fn path_at(nodes: &[Node], offset: usize) -> Option<Vec<usize>> {
    let mut path = Vec::new();
    let mut siblings = nodes;
    loop {
        let index = siblings.partition_point(|node| node.span.end <= offset);
        match siblings.get(index) {
            Some(node) if node.span.start <= offset => {
                path.push(index);
                siblings = &node.children;
            }
            _ => return (!path.is_empty()).then_some(path),
        }
    }
}

/// Whether the Node `id` is at `path`, which may lead nowhere.
pub(crate) fn is_at(nodes: &[Node], path: &[usize], id: NodeId) -> bool {
    match path {
        [] => false,
        [index] => nodes.get(*index).is_some_and(|n| n.id == id),
        [index, rest @ ..] => nodes
            .get(*index)
            .is_some_and(|n| is_at(&n.children, rest, id)),
    }
}

/// Like [`locate`], but looks in and beside `run` first: that is where an
/// edit usually leaves the selection.
pub(crate) fn locate_near(nodes: &[Node], run: &Run, id: NodeId) -> Option<Vec<usize>> {
    let siblings = children_at(nodes, &run.parent_path);
    let from = run.range.start.saturating_sub(2);
    let to = (run.range.end + 2).min(siblings.len());
    match locate(&siblings[from..to], id) {
        Some(mut rest) => {
            rest[0] += from;
            Some([run.parent_path.as_slice(), &rest].concat())
        }
        None => locate(nodes, id),
    }
}

/// Whether white space is content among the children at `path`.
pub(crate) fn preserves_space(mut nodes: &[Node], path: &[usize]) -> bool {
    path.iter().fold(false, |around, &index| {
        let node = &nodes[index];
        nodes = &node.children;
        project::preserves_space(node, around)
    })
}

/// Descends `path` from `nodes`, returning the children slice it names —
/// `nodes` itself for an empty `path` (a top-level target's own siblings).
pub(crate) fn children_at<'a>(nodes: &'a [Node], path: &[usize]) -> &'a [Node] {
    match path {
        [] => nodes,
        [first, rest @ ..] => children_at(&nodes[*first].children, rest),
    }
}

/// The Node at `path`.
pub(crate) fn node_at<'a>(nodes: &'a [Node], path: &[usize]) -> &'a Node {
    let (&index, parent_path) = path.split_last().expect("a path to a Node is never empty");
    &children_at(nodes, parent_path)[index]
}

/// Works out one replacement that changes which Nodes there are, and carries
/// stable ids across it (§Node identity: "an Intent never changes the ID of
/// a Node it did not create or delete"). `parent_path` locates the one
/// parent whose children change (empty for the top-level list);
/// `old_range` is the half-open range of that parent's *old* children the
/// edit replaces — empty for a pure insert, non-empty for a pure delete.
///
/// Nodes outside `old_range` keep their old id and are confirmed unchanged
/// by content along the way; Nodes inside it are the edit's actual result
/// and get ids freshly allocated from `next_id`, which only ever grows,
/// never reused (§Node identity).
pub(crate) fn apply_structural(
    doc: Doc,
    splice_range: Range<usize>,
    replacement: String,
    parent_path: &[usize],
    old_range: Range<usize>,
    next_id: &mut u32,
) -> Result<Edit, Refusal> {
    let removed = replacement.is_empty().then(|| splice_range.clone());
    let siblings = children_at(doc.nodes, parent_path);
    let run = run_beside(siblings, parent_path, &old_range);
    let splices = vec![Splice {
        range: splice_range,
        text: replacement,
    }];
    let new = parse_run(doc, &run, &splices)?;
    let nodes = splice(
        &siblings[run.range.clone()],
        &new,
        old_range.start - run.range.start..old_range.end - run.range.start,
        removed.as_ref(),
        next_id,
    )
    .map_err(|_| doc.others_changed())?;
    Ok(Edit {
        run,
        splices,
        nodes,
    })
}

/// The siblings to parse again when those in `changed` do.
fn run_beside(siblings: &[Node], parent_path: &[usize], changed: &Range<usize>) -> Run {
    // Plain text joins the text it comes to touch, so it is parsed along.
    let is_text = |i: usize| plain_text_content(&siblings[i].kind).is_some();
    let Range { mut start, mut end } = *changed;
    if parent_path.is_empty() {
        (start, end) = (0, siblings.len());
    } else {
        start -= usize::from(start > 0 && is_text(start - 1));
        end += usize::from(end < siblings.len() && is_text(end));
    }
    Run {
        parent_path: parent_path.to_vec(),
        range: start..end,
        tags_only: false,
    }
}

/// Where the Nodes that [`apply_kept`] replaces are after it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Kept {
    /// Inside one new Element.
    Wrapped,
    /// Gone; their children are in their place.
    Unwrapped,
    /// The one Element is where it was, with children it did not have.
    Filled,
}

/// Works out one replacement of the siblings `old_range` that keeps them, or
/// their children, as `kept` says. White space between them may change, and
/// lines inside them may move sideways.
pub(crate) fn apply_kept(
    doc: Doc,
    splice: Splice,
    parent_path: &[usize],
    old_range: Range<usize>,
    kept: Kept,
    next_id: &mut u32,
) -> Result<Edit, Refusal> {
    let siblings = children_at(doc.nodes, parent_path);
    let run = run_beside(siblings, parent_path, &old_range);
    let splices = vec![splice];
    let mut new = parse_run(doc, &run, &splices)?;
    let before = &siblings[run.range.start..old_range.start];
    let after = &siblings[old_range.end..run.range.end];
    let old = &siblings[old_range];
    let same = if let Kept::Unwrapped = kept {
        let children = old.iter().flat_map(|node| &node.children);
        carry_over(
            before.iter().chain(children).chain(after),
            &mut new,
            next_id,
        )
    } else {
        // Markup, so it joins no text on either side.
        let place = before.len();
        new.len() == place + 1 + after.len()
            && carry_over(before, &mut new[..place], next_id)
            && carry_over(after, &mut new[place + 1..], next_id)
            && match kept {
                Kept::Wrapped => {
                    new[place].id = new_id(next_id);
                    carry_over(old, &mut new[place].children, next_id)
                }
                _ => {
                    for child in &mut new[place].children {
                        give_new_ids(child, next_id);
                    }
                    new[place].id = old[0].id;
                    same_kind(&old[0].kind, &new[place].kind).is_ok()
                }
            }
    };
    if !same {
        return Err(doc.others_changed());
    }
    Ok(Edit {
        run,
        splices,
        nodes: new,
    })
}

/// Works out one replacement within the siblings `changed` that changes only
/// white space: every Node keeps its id.
pub(crate) fn apply_spaced(
    doc: Doc,
    splice: Splice,
    parent_path: &[usize],
    changed: Range<usize>,
    next_id: &mut u32,
) -> Result<Edit, Refusal> {
    let siblings = children_at(doc.nodes, parent_path);
    let run = run_beside(siblings, parent_path, &changed);
    let splices = vec![splice];
    let mut new = parse_run(doc, &run, &splices)?;
    if !carry_over(&siblings[run.range.clone()], &mut new, next_id) {
        let reason = Reason::Internal("Format changed more than white space".into());
        return Err(Refusal { reason });
    }
    Ok(Edit {
        run,
        splices,
        nodes: new,
    })
}

/// Gives `new` the ids of `old`, whole subtrees included, when they are the
/// same Nodes but for white space in and between texts. Texts of `old` with
/// nothing between them are one in `new`. `false` when they are not the same.
fn carry_over<'a>(
    old: impl IntoIterator<Item = &'a Node>,
    new: &mut [Node],
    next_id: &mut u32,
) -> bool {
    fn letters<'a>(text: &'a str) -> impl Iterator<Item = char> + Clone + 'a {
        text.chars().filter(|c| !c.is_whitespace())
    }
    let mut old = old.into_iter().peekable();
    let mut new = new.iter_mut().peekable();
    loop {
        let mut texts = Vec::new();
        while let Some(node) = old.next_if(|n| plain_text_content(&n.kind).is_some()) {
            texts.push(node);
        }
        let content = |node: &'a Node| letters(plain_text_content(&node.kind).unwrap_or_default());
        let mut joined = new.next_if(|n| plain_text_content(&n.kind).is_some());
        // An HTML end tag that closes nothing is no Node, but keeps the texts
        // beside it apart.
        while new
            .peek()
            .is_some_and(|n| plain_text_content(&n.kind).is_some())
        {
            let (Some(text), false) = (joined.take(), texts.is_empty()) else {
                return false;
            };
            let old = texts.remove(0);
            let same = letters(plain_text_content(&text.kind).unwrap_or_default());
            if !same.eq(content(old)) {
                return false;
            }
            text.id = old.id;
            joined = new.next();
        }
        let joined_content = joined
            .as_ref()
            .and_then(|node| plain_text_content(&node.kind))
            .unwrap_or_default();
        if !letters(joined_content).eq(texts.iter().flat_map(|node| content(node))) {
            return false;
        }
        if let Some(joined) = joined {
            let written = texts.iter().find(|node| content(node).next().is_some());
            joined.id = match written.or(texts.first()) {
                Some(node) => node.id,
                None => new_id(next_id),
            };
        }
        let (old, new) = match (old.next(), new.next()) {
            (Some(old), Some(new)) => (old, new),
            (None, None) => return true,
            _ => return false,
        };
        let same = match (&old.kind, &new.kind) {
            (
                NodeKind::Leaf(LeafKind::Comment { content: old, .. }),
                NodeKind::Leaf(LeafKind::Comment { content: new, .. }),
            ) => letters(old).eq(letters(new)),
            (old, new) => same_kind(old, new).is_ok() || same_but_line_ends(old, new),
        };
        new.id = old.id;
        if !same || !carry_over(&old.children, &mut new.children, next_id) {
            return false;
        }
    }
}

/// `text[range]`, which holds whole `nodes`, with its lines moved sideways:
/// each that starts with `from` starts with `to` instead. The first line, blank
/// lines, and lines where white space is content stay as they are.
pub(crate) fn moved_lines(
    Doc {
        text,
        nodes,
        format,
    }: Doc,
    range: Range<usize>,
    (from, to): (&str, &str),
) -> String {
    let mut fixed = Vec::new();
    if from != to {
        nodes
            .iter()
            .for_each(|node| add_fixed(text, node, format, &mut fixed));
    }
    let mut out = String::with_capacity(range.len());
    let mut start = range.start;
    for line in text[range.clone()].split_inclusive('\n') {
        let is_fixed = || {
            let next = fixed.partition_point(|part: &Range<usize>| part.end < start);
            fixed.get(next).is_some_and(|part| part.start < start)
        };
        match line.strip_prefix(from) {
            Some(rest) if start > range.start && !line.trim().is_empty() && !is_fixed() => {
                out.push_str(to);
                out.push_str(rest);
            }
            _ => out.push_str(line),
        }
        start += line.len();
    }
    out
}

/// Adds the parts of `node` where white space at the start of a line is
/// content, in source order.
fn add_fixed(text: &str, node: &Node, format: SourceFormat, fixed: &mut Vec<Range<usize>>) {
    match &node.kind {
        NodeKind::Element { preserves, .. } => {
            let (open, close) = tag_spans(node);
            if text[open.clone()].contains('\n') {
                let spans = project::attribute_spans(text, open.clone(), format);
                fixed.extend(spans.into_iter().map(|span| span.value));
            }
            if *preserves == Some(true) {
                fixed.push(open.end..close.start);
            } else {
                for child in &node.children {
                    add_fixed(text, child, format, fixed);
                }
            }
        }
        NodeKind::Leaf(LeafKind::Text { cdata: true, .. } | LeafKind::Declaration { .. }) => {
            fixed.push(node.span.clone());
        }
        NodeKind::Leaf(_) => {}
    }
}

/// What `text` is among the children of an Element, with its places in it.
pub(crate) fn parse_content(text: &str, format: SourceFormat) -> Option<Vec<Node>> {
    match format {
        SourceFormat::Xml => parse_xml_content(text, xml::MAX_DEPTH + 1),
        SourceFormat::Html | SourceFormat::Markdown => reparse(text, format).ok(),
    }
}

/// The refusal when the text parses, yet a Node beside the edit is not what
/// it was: two texts that now touch have become one.
fn joins_texts() -> Refusal {
    Refusal {
        reason: Reason::JoinsTexts,
    }
}

/// Replaces `old[old_range]` with whatever `new` has in its place: the
/// prefix and suffix around the range must still match `old` by content
/// (ids carried over); whatever lies between them in `new` — zero Nodes for
/// a delete, one or more for an insert — gets fresh ids, recursively.
///
/// These shapes are special-cased ahead of that default, each a Node
/// surviving in a different position (or under a different parent, or with
/// different content) rather than lining up position-for-position with its
/// old self:
/// - A removal (nothing put in place of the spliced-out text) may also cut
///   into the plain Text on either side, and joins what is left of the two
///   into one Text Node on reparse. [`removal_shape`] detects and carries
///   it.
/// - A Move (`old_range` is two or more Nodes — the moved Node, its swap
///   partner, and anything skipped between them) whose two endpoints swap
///   content while everything between them stays the same, same order —
///   [`move_shape`] carries every one of their ids onto its new position
///   (M7). `mv`'s own M14 extension widens `old_range` to include `hi`'s
///   (the swap's larger-index endpoint's) own trailing hidden-whitespace
///   sibling too, carrying its own blank-line run along with it instead of
///   stranding it with `lo` — [`move_trailing_blank_shape`] detects and
///   carries it (§Extent's **Trailing blank lines**, M14). `mv`'s own M15
///   extension
///   further widens `old_range`'s start backward past `lo`'s own
///   leading-comment chain, and its matching ahead past `hi`'s own, so
///   both endpoints bring their own chain along too —
///   [`move_leading_comments_shape`] detects and carries it (§Extent's
///   **leading comments**, M15). `mv`'s own M20 extension further widens
///   `old_range`'s matching ahead past `hi`'s own single Trailing
///   comment too (chained ahead of M14's own widening), and includes
///   `lo`'s own, already inside `old_range`, so both endpoints bring
///   their own Trailing comment along too —
///   [`move_trailing_comments_shape`] detects and carries it (§Extent's
///   **Trailing comment**, M20).
fn splice(
    old: &[Node],
    new: &[Node],
    old_range: Range<usize>,
    removed: Option<&Range<usize>>,
    next_id: &mut u32,
) -> Result<Vec<Node>, String> {
    if let Some(removed) = removed {
        if let Some(result) = removal_shape(old, new, &old_range, removed)? {
            return Ok(result);
        }
    }
    if let Some(result) = move_leading_comments_shape(
        &old[..old_range.start],
        &old[old_range.clone()],
        &old[old_range.end..],
        new,
        next_id,
    )? {
        return Ok(result);
    }
    if let Some(result) = move_trailing_comments_shape(
        &old[..old_range.start],
        &old[old_range.clone()],
        &old[old_range.end..],
        new,
        next_id,
    )? {
        return Ok(result);
    }
    if let Some(result) = move_trailing_blank_shape(
        &old[..old_range.start],
        &old[old_range.clone()],
        &old[old_range.end..],
        new,
        next_id,
    )? {
        return Ok(result);
    }
    if let Some(result) = move_shape(
        &old[..old_range.start],
        &old[old_range.clone()],
        &old[old_range.end..],
        new,
    )? {
        return Ok(result);
    }

    let old_before = &old[..old_range.start];
    let old_after = &old[old_range.end..];
    let after_len = old_after.len();
    if new.len() < old_before.len() + after_len {
        return Err("the edit produced fewer Nodes than its untouched siblings alone".to_string());
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..new.len() - after_len];
    let new_after = &new[new.len() - after_len..];

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    for n in new_middle {
        result.push(assign_fresh_ids(n, next_id));
    }
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(result)
}

/// Move shape: `old_middle` (`old_range`'s two or more Nodes) is the moved
/// Node, its swap partner, and anything skipped between them (§Move, M7) —
/// matches when `new`'s replacement at that position has the same count,
/// its first Node matches `old_middle`'s last one by content (`carry_ids`)
/// and its last Node matches `old_middle`'s first one, with everything
/// strictly between matching `old_middle`'s own middle, same order —
/// carrying every one of those ids onto its new position instead of
/// `splice`'s default "assign everything in `old_range` a fresh id".
/// Returns `Ok(None)` when `old_middle` has fewer than two Nodes, the
/// count doesn't line up, or the content doesn't match this shape
/// (deferring to `splice`'s normal path).
fn move_shape(
    old_before: &[Node],
    old_middle: &[Node],
    old_after: &[Node],
    new: &[Node],
) -> Result<Option<Vec<Node>>, String> {
    if old_middle.len() < 2 {
        return Ok(None);
    }
    let after_len = old_after.len();
    if new.len() != old_before.len() + old_middle.len() + after_len {
        return Ok(None);
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..new.len() - after_len];
    let new_after = &new[new.len() - after_len..];

    let Ok(first) = carry_ids(
        old_middle.last().expect("len >= 2 checked above"),
        &new_middle[0],
    ) else {
        return Ok(None);
    };
    let Ok(last) = carry_ids(
        &old_middle[0],
        new_middle.last().expect("len >= 2 checked above"),
    ) else {
        return Ok(None);
    };
    let mut middle = Vec::with_capacity(new_middle.len());
    middle.push(first);
    for (o, n) in old_middle[1..old_middle.len() - 1]
        .iter()
        .zip(new_middle[1..new_middle.len() - 1].iter())
    {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }
    middle.push(last);

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.extend(middle);
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// Move-with-Trailing-blank shape (M14): like [`move_shape`], but
/// `old_middle`'s own structure, before the swap, is `[lo's own core, 0 or
/// 1 untouched separator Nodes, hi's own core, hi's own trailing
/// hidden-whitespace sibling]` — `mv`'s own M14 extension widens
/// `old_range` to include that last Node (via `widen_for_trailing_blank`,
/// M9/M12) so `hi`'s own blank-line run travels with it instead of being
/// stranded with `lo` after the swap (see the M14 plan, "Why only one side
/// needs widening" — `lo`'s own side, facing the untouched separator,
/// never needs this; it already travels correctly inside `move_shape`'s
/// own preserved middle). After the swap: `hi`'s own core first, then its
/// own captured blank-line run — merged into the untouched separator's own
/// Node when one exists (two adjacent plain Text spans cannot survive
/// reparse apart; the *untouched* separator's own old id wins, the same
/// "surviving neighbor" convention as [`removal_shape`]),
/// or standing alone with a fresh id when there is no separator to merge
/// into — then `lo`'s own core, then whatever `trailing_blank_run_len`
/// left behind of `hi`'s own former trailing sibling (carrying *that*
/// Node's own old id, same "surviving sibling" convention). Returns
/// `Ok(None)` when `old_middle` is too short, its last Node isn't a
/// genuine widened trailing-blank sibling, there is more than one
/// untouched separator Node (not expected — adjacent plain Text already
/// merges at parse time), or the content doesn't line up this way
/// (deferring to `move_shape`'s own plain-swap path).
fn move_trailing_blank_shape(
    old_before: &[Node],
    old_middle: &[Node],
    old_after: &[Node],
    new: &[Node],
    next_id: &mut u32,
) -> Result<Option<Vec<Node>>, String> {
    if old_middle.len() < 3 {
        return Ok(None);
    }
    let hi_ws = old_middle.last().expect("len >= 3 checked above");
    if !is_hidden_whitespace(hi_ws) {
        return Ok(None);
    }
    let hi_ws_content =
        plain_text_content(&hi_ws.kind).expect("is_hidden_whitespace implies plain Text");
    let run_len = trailing_blank_run_len(hi_ws_content);
    if run_len == 0 {
        return Ok(None);
    }
    let captured = &hi_ws_content[..run_len];
    let remainder = &hi_ws_content[run_len..];

    let hi_core = &old_middle[old_middle.len() - 2];
    let lo_core = &old_middle[0];
    let separators = &old_middle[1..old_middle.len() - 2];
    if separators.len() > 1 || separators.first().is_some_and(|s| !is_hidden_whitespace(s)) {
        return Ok(None);
    }

    let after_len = old_after.len();
    let new_middle_len = old_middle.len() + usize::from(separators.is_empty());
    if new.len() != old_before.len() + new_middle_len + after_len {
        return Ok(None);
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
    let new_after = &new[new.len() - after_len..];

    let Ok(hi_carried) = carry_ids(hi_core, &new_middle[0]) else {
        return Ok(None);
    };

    let (captured_node, next_index) = match separators.first() {
        Some(sep) => {
            let sep_content =
                plain_text_content(&sep.kind).expect("checked is_hidden_whitespace above");
            let expected = format!("{captured}{sep_content}");
            let Some(merged_content) = plain_text_content(&new_middle[1].kind) else {
                return Ok(None);
            };
            if merged_content != expected {
                return Ok(None);
            }
            (
                Node {
                    found: Default::default(),
                    id: sep.id,
                    kind: new_middle[1].kind.clone(),
                    children: Vec::new(),
                    span: new_middle[1].span.clone(),
                },
                2,
            )
        }
        None => {
            let Some(standalone_content) = plain_text_content(&new_middle[1].kind) else {
                return Ok(None);
            };
            if standalone_content != captured {
                return Ok(None);
            }
            (assign_fresh_ids(&new_middle[1], next_id), 2)
        }
    };

    let Ok(lo_carried) = carry_ids(lo_core, &new_middle[next_index]) else {
        return Ok(None);
    };

    let Some(remainder_content) = plain_text_content(&new_middle[next_index + 1].kind) else {
        return Ok(None);
    };
    if remainder_content != remainder {
        return Ok(None);
    }
    let remainder_node = Node {
        found: Default::default(),
        id: hi_ws.id,
        kind: new_middle[next_index + 1].kind.clone(),
        children: Vec::new(),
        span: new_middle[next_index + 1].span.clone(),
    };

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.push(hi_carried);
    result.push(captured_node);
    result.push(lo_carried);
    result.push(remainder_node);
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// Length of a leading-comment chain stacked at the very front of
/// `nodes` — forward mirror of [`widen_for_leading_comments`]'s own
/// attachment rule, reading each Node's own content directly (no `text`
/// parameter needed, unlike the splice-time check `mv` runs before
/// building its replacement) — used by [`move_leading_comments_shape`]'s
/// own independent re-derivation of `old_middle`'s shape (§Extent's
/// **leading comments**, M10/M15). Returns 0 when `nodes` doesn't start
/// with one.
pub(crate) fn leading_group_len(nodes: &[Node]) -> usize {
    let mut i = 0;
    while i + 1 < nodes.len() && is_comment(&nodes[i]) {
        let separator = &nodes[i + 1];
        let attached = is_hidden_whitespace(separator)
            && plain_text_content(&separator.kind).is_some_and(|c| trailing_blank_run_len(c) == 0);
        if !attached {
            break;
        }
        i += 2;
    }
    i
}

/// Backward mirror of [`leading_group_len`]: how far a leading-comment
/// chain stacked directly before `nodes[core_index]` extends — `0` when
/// there is nothing to sweep.
fn trailing_group_len(nodes: &[Node], core_index: usize) -> usize {
    let mut start = core_index;
    while start >= 2 {
        let separator = &nodes[start - 1];
        let comment = &nodes[start - 2];
        let attached = is_comment(comment)
            && is_hidden_whitespace(separator)
            && plain_text_content(&separator.kind).is_some_and(|c| trailing_blank_run_len(c) == 0);
        if !attached {
            break;
        }
        start -= 2;
    }
    core_index - start
}

/// Move-with-leading-comments shape (M15): like [`move_shape`]/
/// [`move_trailing_blank_shape`], but `old_middle` carries `lo`'s own
/// leading-comment chain at its very front and/or `hi`'s own
/// leading-comment chain stacked directly against `hi`'s own core (with
/// `hi`'s own trailing blank-line run, M14, still immediately after `hi`'s
/// core when present) — `mv`'s own M15 extension widens `old_range`'s
/// start backward past `lo`'s own chain, and its matching ahead past
/// `hi`'s own chain too (§Extent's **leading comments**, M10). Detects
/// both groups structurally (independently of whatever `mv` itself
/// computed, the same "re-derive from content" discipline every other
/// shape here follows), then carries each group's own ids onto `new`'s
/// reordered front (`hi`'s group first) and back (`lo`'s group last)
/// position-for-position — every comment (and its own separator) keeps
/// its own old id, never a fresh one (§Node identity) — reusing
/// `move_trailing_blank_shape`'s own "merge into the surviving separator,
/// or stand alone" rule for `hi`'s own trailing-blank run when present.
/// Returns `Ok(None)` when neither endpoint actually has its own chain
/// (deferring to `move_trailing_blank_shape`'s/`move_shape`'s own
/// plain-swap path), `old_middle` is too short, or the content doesn't
/// line up this way — including the one combination this plan leaves a
/// Refusal rather than a handled case: `hi`'s own trailing-blank run with
/// nothing left between the two groups once widened, merging directly
/// into `lo`'s own core content instead of a dedicated separator Node (see
/// the M15 plan's "Interaction with M14").
fn move_leading_comments_shape(
    old_before: &[Node],
    old_middle: &[Node],
    old_after: &[Node],
    new: &[Node],
    next_id: &mut u32,
) -> Result<Option<Vec<Node>>, String> {
    if old_middle.len() < 2 {
        return Ok(None);
    }
    let lo_chain_len = leading_group_len(old_middle);
    if lo_chain_len >= old_middle.len() {
        return Ok(None);
    }
    let lo_core_index = lo_chain_len;

    let last = old_middle.last().expect("len >= 2 checked above");
    let tail_present = old_middle.len() > lo_core_index + 1
        && is_hidden_whitespace(last)
        && plain_text_content(&last.kind).is_some_and(|c| trailing_blank_run_len(c) > 0);
    let hi_core_index = old_middle.len() - 1 - usize::from(tail_present);
    if hi_core_index <= lo_core_index {
        return Ok(None);
    }
    let hi_chain_start = hi_core_index - trailing_group_len(old_middle, hi_core_index);
    if hi_chain_start <= lo_core_index {
        return Ok(None);
    }
    if lo_chain_len == 0 && hi_chain_start == hi_core_index {
        return Ok(None); // neither side has its own chain: defer to the plain shapes
    }

    let lo_group = &old_middle[..=lo_core_index];
    let true_middle = &old_middle[lo_core_index + 1..hi_chain_start];
    let hi_group = &old_middle[hi_chain_start..=hi_core_index];
    if true_middle.len() > 1
        || true_middle
            .first()
            .is_some_and(|s| !is_hidden_whitespace(s))
    {
        return Ok(None); // never happens: adjacent plain Text already merges at parse time
    }

    let after_len = old_after.len();

    if !tail_present {
        let new_middle_len = hi_group.len() + true_middle.len() + lo_group.len();
        if new.len() != old_before.len() + new_middle_len + after_len {
            return Ok(None);
        }
        let new_before = &new[..old_before.len()];
        let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
        let new_after = &new[new.len() - after_len..];

        let mut middle = Vec::with_capacity(new_middle_len);
        for (o, n) in hi_group
            .iter()
            .chain(true_middle.iter())
            .chain(lo_group.iter())
            .zip(new_middle.iter())
        {
            let Ok(carried) = carry_ids(o, n) else {
                return Ok(None);
            };
            middle.push(carried);
        }

        let mut result = Vec::with_capacity(new.len());
        for (o, n) in old_before.iter().zip(new_before.iter()) {
            result.push(carry_ids(o, n)?);
        }
        result.extend(middle);
        for (o, n) in old_after.iter().zip(new_after.iter()) {
            result.push(carry_ids(o, n)?);
        }
        return Ok(Some(result));
    }

    // `hi`'s own trailing blank-line run (M14) travels with it too.
    let hi_ws = last;
    let hi_ws_content = plain_text_content(&hi_ws.kind).expect("checked by tail_present");
    let run_len = trailing_blank_run_len(hi_ws_content);
    let captured = &hi_ws_content[..run_len];
    let remainder = &hi_ws_content[run_len..];

    let new_middle_len = hi_group.len() + 1 + lo_group.len() + 1;
    if new.len() != old_before.len() + new_middle_len + after_len {
        return Ok(None);
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
    let new_after = &new[new.len() - after_len..];

    let mut middle = Vec::with_capacity(new_middle_len);
    for (o, n) in hi_group.iter().zip(new_middle[..hi_group.len()].iter()) {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }

    let (captured_node, next_index) = match true_middle.first() {
        Some(sep) => {
            let sep_content =
                plain_text_content(&sep.kind).expect("checked is_hidden_whitespace above");
            let expected = format!("{captured}{sep_content}");
            let Some(merged_content) = plain_text_content(&new_middle[hi_group.len()].kind) else {
                return Ok(None);
            };
            if merged_content != expected {
                return Ok(None);
            }
            (
                Node {
                    found: Default::default(),
                    id: sep.id,
                    kind: new_middle[hi_group.len()].kind.clone(),
                    children: Vec::new(),
                    span: new_middle[hi_group.len()].span.clone(),
                },
                hi_group.len() + 1,
            )
        }
        None => {
            let Some(standalone_content) = plain_text_content(&new_middle[hi_group.len()].kind)
            else {
                return Ok(None);
            };
            if standalone_content != captured {
                return Ok(None);
            }
            (
                assign_fresh_ids(&new_middle[hi_group.len()], next_id),
                hi_group.len() + 1,
            )
        }
    };
    middle.push(captured_node);

    for (o, n) in lo_group
        .iter()
        .zip(new_middle[next_index..next_index + lo_group.len()].iter())
    {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }

    let remainder_index = next_index + lo_group.len();
    let Some(remainder_content) = plain_text_content(&new_middle[remainder_index].kind) else {
        return Ok(None);
    };
    if remainder_content != remainder {
        return Ok(None);
    }
    middle.push(Node {
        found: Default::default(),
        id: hi_ws.id,
        kind: new_middle[remainder_index].kind.clone(),
        children: Vec::new(),
        span: new_middle[remainder_index].span.clone(),
    });

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.extend(middle);
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// Does `nodes[index]` have its own single **Trailing comment** (§Extent,
/// story 29) directly after it — span adjacency alone, no `text` needed,
/// the same "re-derive from content" discipline [`leading_group_len`]
/// already uses. Unlike leading comments (M10), never a stack —
/// [`widen_for_trailing_comment`] only ever swallows one.
fn has_own_trailing_comment(nodes: &[Node], index: usize) -> bool {
    match nodes.get(index + 1) {
        Some(comment) => is_comment(comment) && comment.span.start == nodes[index].span.end,
        None => false,
    }
}

/// Move-with-Trailing-comment shape (M20): like
/// [`move_trailing_blank_shape`], but `lo`'s and/or `hi`'s own core may be
/// directly followed by its own single Trailing comment (§Extent, story
/// 29) before `hi`'s own trailing blank-line run (M14), if any. Detects
/// both possible comments structurally, then carries each one's own old
/// id along with the core Node it is attached to, reusing
/// `move_trailing_blank_shape`'s own "merge into the surviving separator,
/// or stand alone" rule for `hi`'s own trailing blank-line run when
/// present. Returns `Ok(None)` when neither endpoint has its own Trailing
/// comment (deferring to `move_trailing_blank_shape`'s/`move_shape`'s own
/// plain-swap path), `old_middle` is too short, `lo` or `hi` also has its
/// own leading-comment chain (M15) — that composition stays a Refusal,
/// not a handled case, see the M20 plan's "Interaction with M14/M15" —
/// or the content doesn't line up this way.
fn move_trailing_comments_shape(
    old_before: &[Node],
    old_middle: &[Node],
    old_after: &[Node],
    new: &[Node],
    next_id: &mut u32,
) -> Result<Option<Vec<Node>>, String> {
    if old_middle.len() < 2 || leading_group_len(old_middle) > 0 {
        return Ok(None);
    }
    let lo_has_comment = has_own_trailing_comment(old_middle, 0);
    let lo_group_len = 1 + usize::from(lo_has_comment);
    if lo_group_len >= old_middle.len() {
        return Ok(None);
    }

    let last = old_middle.last().expect("len >= 2 checked above");
    let tail_present = old_middle.len() > lo_group_len + 1
        && is_hidden_whitespace(last)
        && plain_text_content(&last.kind).is_some_and(|c| trailing_blank_run_len(c) > 0);
    let end_index = old_middle.len() - 1 - usize::from(tail_present);
    if end_index < lo_group_len {
        return Ok(None);
    }
    let hi_has_comment =
        end_index > lo_group_len && has_own_trailing_comment(old_middle, end_index - 1);
    let hi_core_index = end_index - usize::from(hi_has_comment);
    if hi_core_index < lo_group_len || trailing_group_len(old_middle, hi_core_index) > 0 {
        return Ok(None);
    }
    if !lo_has_comment && !hi_has_comment {
        return Ok(None); // neither side has its own Trailing comment
    }
    let hi_group_len = 1 + usize::from(hi_has_comment);

    let lo_group = &old_middle[..lo_group_len];
    let true_middle = &old_middle[lo_group_len..hi_core_index];
    let hi_group = &old_middle[hi_core_index..hi_core_index + hi_group_len];
    if true_middle.len() > 1
        || true_middle
            .first()
            .is_some_and(|s| !is_hidden_whitespace(s))
    {
        return Ok(None); // never happens: adjacent plain Text already merges at parse time
    }

    let after_len = old_after.len();

    if !tail_present {
        let new_middle_len = hi_group.len() + true_middle.len() + lo_group.len();
        if new.len() != old_before.len() + new_middle_len + after_len {
            return Ok(None);
        }
        let new_before = &new[..old_before.len()];
        let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
        let new_after = &new[new.len() - after_len..];

        let mut middle = Vec::with_capacity(new_middle_len);
        for (o, n) in hi_group
            .iter()
            .chain(true_middle.iter())
            .chain(lo_group.iter())
            .zip(new_middle.iter())
        {
            let Ok(carried) = carry_ids(o, n) else {
                return Ok(None);
            };
            middle.push(carried);
        }

        let mut result = Vec::with_capacity(new.len());
        for (o, n) in old_before.iter().zip(new_before.iter()) {
            result.push(carry_ids(o, n)?);
        }
        result.extend(middle);
        for (o, n) in old_after.iter().zip(new_after.iter()) {
            result.push(carry_ids(o, n)?);
        }
        return Ok(Some(result));
    }

    // `hi`'s own trailing blank-line run (M14) travels with it too.
    let hi_ws = last;
    let hi_ws_content = plain_text_content(&hi_ws.kind).expect("checked by tail_present");
    let run_len = trailing_blank_run_len(hi_ws_content);
    let captured = &hi_ws_content[..run_len];
    let remainder = &hi_ws_content[run_len..];

    let new_middle_len = hi_group.len() + 1 + lo_group.len() + 1;
    if new.len() != old_before.len() + new_middle_len + after_len {
        return Ok(None);
    }
    let new_before = &new[..old_before.len()];
    let new_middle = &new[old_before.len()..old_before.len() + new_middle_len];
    let new_after = &new[new.len() - after_len..];

    let mut middle = Vec::with_capacity(new_middle_len);
    for (o, n) in hi_group.iter().zip(new_middle[..hi_group.len()].iter()) {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }

    let (captured_node, next_index) = match true_middle.first() {
        Some(sep) => {
            let sep_content =
                plain_text_content(&sep.kind).expect("checked is_hidden_whitespace above");
            let expected = format!("{captured}{sep_content}");
            let Some(merged_content) = plain_text_content(&new_middle[hi_group.len()].kind) else {
                return Ok(None);
            };
            if merged_content != expected {
                return Ok(None);
            }
            (
                Node {
                    found: Default::default(),
                    id: sep.id,
                    kind: new_middle[hi_group.len()].kind.clone(),
                    children: Vec::new(),
                    span: new_middle[hi_group.len()].span.clone(),
                },
                hi_group.len() + 1,
            )
        }
        None => {
            let Some(standalone_content) = plain_text_content(&new_middle[hi_group.len()].kind)
            else {
                return Ok(None);
            };
            if standalone_content != captured {
                return Ok(None);
            }
            (
                assign_fresh_ids(&new_middle[hi_group.len()], next_id),
                hi_group.len() + 1,
            )
        }
    };
    middle.push(captured_node);

    for (o, n) in lo_group
        .iter()
        .zip(new_middle[next_index..next_index + lo_group.len()].iter())
    {
        let Ok(carried) = carry_ids(o, n) else {
            return Ok(None);
        };
        middle.push(carried);
    }

    let remainder_index = next_index + lo_group.len();
    let Some(remainder_content) = plain_text_content(&new_middle[remainder_index].kind) else {
        return Ok(None);
    };
    if remainder_content != remainder {
        return Ok(None);
    }
    middle.push(Node {
        found: Default::default(),
        id: hi_ws.id,
        kind: new_middle[remainder_index].kind.clone(),
        children: Vec::new(),
        span: new_middle[remainder_index].span.clone(),
    });

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in old_before.iter().zip(new_before.iter()) {
        result.push(carry_ids(o, n)?);
    }
    result.extend(middle);
    for (o, n) in old_after.iter().zip(new_after.iter()) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// `old_range`'s Nodes went away and nothing took their place. The text cut
/// out, `removed`, may reach into the plain Text Nodes on either side: a
/// delete takes its line break, indentation and **Trailing blank lines**
/// along. What is left of those two is one Text Node after the reparse, or
/// none. It keeps the left one's id, or the right one's when nothing of the
/// left is left. Returns `Ok(None)` when `new` does not line up this way,
/// deferring to `splice`'s normal path.
fn removal_shape(
    old: &[Node],
    new: &[Node],
    old_range: &Range<usize>,
    removed: &Range<usize>,
) -> Result<Option<Vec<Node>>, String> {
    // An HTML end tag that closes nothing can be between: then they stay
    // apart.
    let left = (old[..old_range.start].last()).filter(|n| removed.start <= n.span.end);
    let right = (old.get(old_range.end)).filter(|n| n.span.start <= removed.end);
    let left_text =
        left.and_then(|n| Some(&plain_text_content(&n.kind)?[..removed.start - n.span.start]));
    let right_text =
        right.and_then(|n| Some(&plain_text_content(&n.kind)?[removed.end - n.span.start..]));
    let before = &old[..old_range.start - usize::from(left_text.is_some())];
    let after = &old[old_range.end + usize::from(right_text.is_some())..];

    let left_text = left_text.unwrap_or_default();
    let joined = format!("{left_text}{}", right_text.unwrap_or_default());
    let survivor = if left_text.is_empty() { right } else { left };
    let joined_len = usize::from(!joined.is_empty());
    if new.len() != before.len() + joined_len + after.len() {
        return Ok(None);
    }

    let mut result = Vec::with_capacity(new.len());
    for (o, n) in before.iter().zip(new) {
        result.push(carry_ids(o, n)?);
    }
    if !joined.is_empty() {
        let n = &new[before.len()];
        if plain_text_content(&n.kind) != Some(joined.as_str()) {
            return Ok(None);
        }
        result.push(Node {
            found: Default::default(),
            id: survivor.expect("joined text came from a neighbor").id,
            ..n.clone()
        });
    }
    for (o, n) in after.iter().zip(&new[before.len() + joined_len..]) {
        result.push(carry_ids(o, n)?);
    }
    Ok(Some(result))
}

/// Byte length, from the start of a hidden-whitespace Node's own content,
/// of the blank-line run to swallow (§Extent's **Trailing blank lines**,
/// M9) — 0 when fewer than two line breaks exist (no blank line, the
/// ordinary one-line separator). Otherwise the offset just before the *last* line break — so
/// the final line (the indentation leading into whatever comes next, or a
/// parent's close tag) always survives untouched, CRLF kept whole.
pub(crate) fn trailing_blank_run_len(ws_content: &str) -> usize {
    if ws_content.matches('\n').count() < 2 {
        return 0;
    }
    let last_nl = ws_content.rfind('\n').expect("checked above: at least two");
    if last_nl > 0 && ws_content.as_bytes()[last_nl - 1] == b'\r' {
        last_nl - 1
    } else {
        last_nl
    }
}

/// Widens a removal's own end to swallow the target's own trailing
/// blank-line run too, when the sibling right after it (`siblings[index +
/// 1]`) is hidden whitespace with one (§Extent's **Trailing blank
/// lines**, M9) — shared by `delete_node` (M9, which also sweeps leading
/// comments ahead of this, M10) and `MoveTo`'s own removal step (which
/// sweeps leading comments too, via [`widen_for_leading_comments`], M13).
/// Returns the widened span end and the one-past-last sibling index the
/// widened removal now covers — `index + 1` when there is no run to
/// swallow.
pub(crate) fn widen_for_trailing_blank(
    siblings: &[Node],
    text: &str,
    index: usize,
    span_end: usize,
) -> (usize, usize) {
    match siblings.get(index + 1) {
        Some(ws) if is_hidden_whitespace(ws) => {
            let run_len = trailing_blank_run_len(&text[ws.span.clone()]);
            if run_len > 0 {
                (ws.span.start + run_len, index + 2)
            } else {
                (span_end, index + 1)
            }
        }
        _ => (span_end, index + 1),
    }
}

/// Widens a removal's own end over `siblings[index]`'s own **Trailing
/// comment** and the blank before it, when it has one (§Extent, story 29).
/// Callers then run [`widen_for_trailing_blank`] from the last sibling
/// swallowed, matching Extent's own order (Node, Trailing comment, Trailing
/// blank lines). Returns the widened span end and the one-past-last sibling
/// index — `index + 1` when there is no Trailing comment.
pub(crate) fn widen_for_trailing_comment(
    siblings: &[Node],
    text: &str,
    index: usize,
    span_end: usize,
) -> (usize, usize) {
    match trailing_comment_of(siblings, index, text) {
        Some(comment) => (siblings[comment].span.end, comment + 1),
        None => (span_end, index + 1),
    }
}

/// Widens a removal's own start to sweep backward through any stack of
/// leading comments directly above `siblings[index]`, each attached to
/// what follows it (the next comment back, or `siblings[index]` itself) by
/// an ordinary one-line separator — `trailing_blank_run_len == 0`, the
/// same shape a Trailing blank-line run's absence already means — stopping
/// at the first gap that isn't that shape, and at a comment that does not
/// start its own line (§Extent's **leading comments**, M10, M23) — shared by `delete_node` (M10) and `MoveTo`'s own removal step
/// (M13). Returns the one-past-last-swallowed sibling index going
/// backward — `index` itself when there is nothing to sweep.
pub(crate) fn widen_for_leading_comments(siblings: &[Node], text: &str, index: usize) -> usize {
    let mut leading_start = index;
    while leading_start >= 2 {
        let separator = &siblings[leading_start - 1];
        let comment = &siblings[leading_start - 2];
        let attached = is_hidden_whitespace(separator)
            && trailing_blank_run_len(&text[separator.span.clone()]) == 0;
        if attached && is_comment(comment) && starts_line(text, comment.span.start) {
            leading_start -= 2;
        } else {
            break;
        }
    }
    leading_start
}

/// Forward mirror of [`widen_for_leading_comments`]: given the index of a
/// Node a search already picked as "nearest visible sibling", resolves it
/// to its real, terminal owner when it is itself a leading comment
/// attached forward to whatever follows it — walking forward through any
/// stack of comments each attached to the next by an ordinary one-line
/// separator, the same attachment rule `widen_for_leading_comments` reads
/// backward (§Extent's **leading comments**, M10). Returns `index` itself
/// when `siblings[index]` isn't a Comment, or is an orphaned one with
/// nothing attached forward — used by `mv`'s own M15 `Down`-direction
/// partner search, so it never lands on a different Node's own leading
/// comment instead of that Node itself.
pub(crate) fn widen_for_following_comments(siblings: &[Node], text: &str, index: usize) -> usize {
    let mut owner = index;
    while is_comment(&siblings[owner]) && starts_line(text, siblings[owner].span.start) {
        let (Some(separator), Some(_next)) = (siblings.get(owner + 1), siblings.get(owner + 2))
        else {
            break;
        };
        let attached = is_hidden_whitespace(separator)
            && trailing_blank_run_len(&text[separator.span.clone()]) == 0;
        if !attached {
            break;
        }
        owner += 2;
    }
    owner
}

/// Whether only spaces and tabs come before `offset` on its line.
fn starts_line(text: &str, offset: usize) -> bool {
    text[..offset]
        .trim_end_matches([' ', '\t'])
        .chars()
        .next_back()
        .is_none_or(|c| c == '\n' || c == '\r')
}

/// Backward mirror of [`widen_for_following_comments`]: the Node that
/// `siblings[index]` belongs to when it is a **Trailing comment**, else
/// `index` itself. Used by `mv`'s own `Up`-direction partner search (M20),
/// so it never detaches a Trailing comment from its owner.
pub(crate) fn widen_for_preceding_comment(siblings: &[Node], text: &str, index: usize) -> usize {
    if is_trailing_comment(siblings, index, text) {
        same_line_neighbor(siblings, index, text).unwrap_or(index)
    } else {
        index
    }
}

/// A plain (non-CDATA) Text Node's content — CDATA keeps its own
/// `<![CDATA[`/`]]>` shell always, so it never merges with a neighbor.
fn plain_text_content(kind: &NodeKind) -> Option<&str> {
    match kind {
        NodeKind::Leaf(LeafKind::Text {
            cdata: false,
            content,
            ..
        }) => Some(content.as_str()),
        _ => None,
    }
}

/// A Text Node that produces no View row (W7): a [`is_line_space`] where
/// white space is not content.
pub(crate) fn is_hidden_whitespace(node: &Node) -> bool {
    is_line_space(node) && !is_preserved(node)
}

/// Plain Text (non-CDATA) of only white space, with a line break. `Move`
/// skips over these when finding a target's "neighbouring sibling" (§Move,
/// M7), hidden or not.
pub(crate) fn is_line_space(node: &Node) -> bool {
    match plain_text_content(&node.kind) {
        Some(content) => {
            // Most texts end this at their first character.
            content.chars().all(char::is_whitespace)
                && content.bytes().any(|b| b == b'\n' || b == b'\r')
        }
        None => false,
    }
}

fn is_preserved(node: &Node) -> bool {
    matches!(
        node.kind,
        NodeKind::Leaf(LeafKind::Text {
            preserved: true,
            ..
        })
    )
}

/// Is `node` a Comment (§Extent's **leading comments**, M10) — used when
/// scanning backward from a delete's target for Comment-plus-separator
/// pairs stacked directly above it, each attached with no blank line
/// between (`trailing_blank_run_len(...) == 0`) the same way M9 reads a
/// separator's own blank-line run.
pub(crate) fn is_comment(node: &Node) -> bool {
    matches!(node.kind, NodeKind::Leaf(LeafKind::Comment { .. }))
}

/// Is `siblings[index]` a **Trailing comment** (§Extent, story 29): a
/// Comment with a Node other than a Comment before it on the same line, and
/// at most spaces and tabs between. A second Comment on the line is not one.
pub(crate) fn is_trailing_comment(siblings: &[Node], index: usize, text: &str) -> bool {
    is_comment(&siblings[index])
        && same_line_neighbor(siblings, index, text).is_some_and(|i| !is_comment(&siblings[i]))
}

/// The index of `siblings[index]`'s own **Trailing comment**: the next
/// sibling, or the one after a blank.
pub(crate) fn trailing_comment_of(siblings: &[Node], index: usize, text: &str) -> Option<usize> {
    let next = index + 1;
    let comment = next + usize::from(siblings.get(next).is_some_and(is_blank));
    let found = comment < siblings.len()
        && is_trailing_comment(siblings, comment, text)
        && same_line_neighbor(siblings, comment, text) == Some(index);
    found.then_some(comment)
}

/// Plain Text of only spaces and tabs, where they are not content.
pub(crate) fn is_blank(node: &Node) -> bool {
    plain_text_content(&node.kind).is_some_and(|c| c.chars().all(|c| c == ' ' || c == '\t'))
        && !is_preserved(node)
}

/// The sibling before `siblings[index]` on the same line, past a blank.
/// Reads the source: a line break outside the root is not a Node, and one
/// inside a Text Node can be its last.
fn same_line_neighbor(siblings: &[Node], index: usize, text: &str) -> Option<usize> {
    let mut neighbor = index.checked_sub(1)?;
    if is_blank(&siblings[neighbor]) {
        neighbor = neighbor.checked_sub(1)?;
    }
    // In Markdown the `>` of a quote is before it.
    let before = &text[siblings[index - 1].span.end..siblings[index].span.start];
    (!before.contains('\n') && !starts_line(text, siblings[index].span.start)).then_some(neighbor)
}

/// Confirms `old` and `new` match by content — recursively, every
/// descendant too — and returns `new`'s kind/span (fresh, correct for the
/// post-edit text) with `old`'s id. A content mismatch, or a different
/// child count, anywhere in the subtree is a Refusal: the edit's effect
/// reached further than the one parent/range it claimed to touch (e.g. two
/// adjacent Text nodes merging into one across the edit point — see the M4
/// plan's "Open questions").
fn carry_ids(old: &Node, new: &Node) -> Result<Node, String> {
    same_kind(&old.kind, &new.kind)?;
    if old.children.len() != new.children.len() {
        return Err(
            "the edit changed the number of sibling Nodes outside the edited point".to_string(),
        );
    }
    let children = old
        .children
        .iter()
        .zip(new.children.iter())
        .map(|(o, n)| carry_ids(o, n))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Node {
        found: Default::default(),
        id: old.id,
        kind: new.kind.clone(),
        children,
        span: new.span.clone(),
    })
}

/// Gives `nodes[start..]` the ids of `old`, whole subtrees included, one Node
/// each: moved Nodes keep their identity (§Node identity), also where
/// [`splice`] took them for new. The caller knows where they landed. `Err`
/// if they are not the same Nodes by content — not expected, since their
/// text was moved as it was.
pub(crate) fn carry_moved_ids(
    nodes: &mut [Node],
    start: usize,
    old: &[Node],
) -> Result<(), String> {
    for (offset, o) in old.iter().enumerate() {
        let node = nodes.get_mut(start + offset).ok_or("it is gone")?;
        *node = carry_ids(o, node)?;
    }
    Ok(())
}

/// Assigns `n`, and every Node in its subtree, a never-before-used id from
/// `next_id` — the newly created side of an insert (§Node identity).
fn assign_fresh_ids(n: &Node, next_id: &mut u32) -> Node {
    let id = new_id(next_id);
    Node {
        found: Default::default(),
        id,
        kind: n.kind.clone(),
        children: n
            .children
            .iter()
            .map(|c| assign_fresh_ids(c, next_id))
            .collect(),
        span: n.span.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xml<'a>(text: &'a str, nodes: &'a [Node]) -> Doc<'a> {
        let format = SourceFormat::Xml;
        Doc {
            text,
            nodes,
            format,
        }
    }

    /// Otherwise the whole document is parsed again.
    #[test]
    fn a_node_typed_before_an_end_tag_is_a_change_inside_the_parent() {
        let without = "<r><a>\n</a></r>";
        for node in ["<n/>", "<n>é</n>", "<!--c-->", "<n/><n/>"] {
            let with = without.replace("</a>", &format!("{node}</a>"));
            for (old, new) in [(without, &*with), (&*with, without)] {
                let nodes = reparse(old, SourceFormat::Xml).unwrap();
                let edit = apply_text(xml(old, &nodes), new, &mut 100).ok().unwrap();
                let edit = edit.expect("a change");
                assert_eq!(edit.run.parent_path, [0, 0], "{old} to {new}");
                let [splice] = &edit.splices[..] else {
                    panic!("one splice");
                };
                let mut text = old.to_string();
                text.replace_range(splice.range.clone(), &splice.text);
                assert_eq!(text, new);
            }
        }
    }

    #[test]
    fn a_wrong_place_or_a_shared_id_does_not_match_the_text() {
        let text = "<r>\n  <a k=\"1\">é</a><!--c-->\n</r>";
        let nodes = reparse(text, SourceFormat::Xml).unwrap();
        assert!(matches_text(xml(text, &nodes)));

        let mut wrong = nodes.clone();
        wrong[0].children[1].children[0].span.end += 1;
        assert!(!matches_text(xml(text, &wrong)));

        let mut wrong = nodes.clone();
        if let NodeKind::Element { open_tag_span, .. } = &mut wrong[0].children[1].kind {
            open_tag_span.end -= 1;
        }
        assert!(!matches_text(xml(text, &wrong)));

        let mut wrong = nodes;
        wrong[0].children[1].id = wrong[0].id;
        assert!(!matches_text(xml(text, &wrong)));
    }
}
