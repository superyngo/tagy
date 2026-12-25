//! **Format**: writes Nodes again with one child per line, each indented as
//! deep as it stands. Only white space changes, and only where it is layout.

use crate::edit::{self, is_left_open, tag_spans, Doc};
use crate::syntax::{html, SourceFormat};
use crate::tree::node::{LeafKind, Node, NodeKind};
use crate::tree::project;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;

/// What the white space among some siblings is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Content {
    /// Layout: there is no text.
    Lines,
    /// Part of a text, with no Element beside it: only the spaces at line
    /// ends go.
    Text,
    /// **Mixed content**: everything inside stays.
    Mixed,
    /// `xml:space="preserve"`: everything stays, up to an inner `default`.
    Preserved,
}

impl Content {
    /// `preserved`: whether white space is content where `siblings` are.
    pub fn of(siblings: &[Node], preserved: bool) -> Self {
        let is_text = |node: &Node| {
            matches!(node.kind, NodeKind::Leaf(LeafKind::Text { .. })) && !is_space(node)
        };
        let has_text = siblings.iter().any(is_text);
        let mut elements = siblings.iter().map(|node| &node.kind);
        if has_text && elements.any(|kind| matches!(kind, NodeKind::Element { .. })) {
            Self::Mixed
        } else if preserved {
            Self::Preserved
        } else if has_text {
            Self::Text
        } else {
            Self::Lines
        }
    }
}

/// What the siblings at `parent_path` stand in: **Mixed content** when it is
/// so anywhere further out.
fn content_at(nodes: &[Node], parent_path: &[usize]) -> Content {
    let of = |depth: usize| {
        let path = &parent_path[..depth];
        let preserved = edit::preserves_space(nodes, path);
        Content::of(edit::children_at(nodes, path), preserved)
    };
    let mixed = (0..parent_path.len()).any(|depth| of(depth) == Content::Mixed);
    if mixed {
        Content::Mixed
    } else {
        of(parent_path.len())
    }
}

/// Whether a reader of the document sees white space among some siblings. In
/// XML nobody knows, so it counts as layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flow {
    Layout,
    /// Inside an SVG or MathML: only texts there are shown.
    Drawing,
    /// Between two pieces of text, so also between two inline Elements.
    Page,
}

impl Flow {
    fn of(format: SourceFormat) -> Self {
        match format {
            SourceFormat::Xml => Self::Layout,
            SourceFormat::Html => Self::Page,
            SourceFormat::Markdown => unreachable!("Format refuses it"),
        }
    }

    /// The same inside `node`, which stands among these siblings.
    fn inside(self, node: &Node, format: SourceFormat) -> Self {
        let tag = match (&node.kind, format) {
            (NodeKind::Element { tag, .. }, SourceFormat::Html) => tag.to_ascii_lowercase(),
            _ => return self,
        };
        match &*tag {
            "svg" | "math" => Self::Drawing,
            "text" | "textpath" | "tspan" if self == Self::Drawing => Self::Page,
            tag if self == Self::Drawing && !html::has_html_inside(tag) => Self::Drawing,
            tag if NO_TEXT.contains(&tag) => Self::Layout,
            _ => Self::Page,
        }
    }
}

/// HTML Elements that show no text of their own.
const NO_TEXT: &[&str] = &[
    "colgroup", "head", "html", "optgroup", "picture", "select", "table", "tbody", "tfoot",
    "thead", "tr",
];

/// HTML Elements beside which, and at the ends of which, white space is not
/// shown. Any other could be in the middle of a line.
const BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "base",
    "blockquote",
    "body",
    "br",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hgroup",
    "hr",
    "html",
    "legend",
    "li",
    "link",
    "listing",
    "main",
    "menu",
    "meta",
    "nav",
    "ol",
    "optgroup",
    "option",
    "p",
    "plaintext",
    "pre",
    "search",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "ul",
    "xmp",
];

fn is_block(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Element { tag, .. } => BLOCKS.iter().any(|name| name.eq_ignore_ascii_case(tag)),
        NodeKind::Leaf(LeafKind::Declaration { .. }) => true,
        NodeKind::Leaf(_) => false,
    }
}

/// What a project says about the style of its files, as in `.editorconfig`.
/// What it does not say is as the file itself has it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FormatStyle {
    /// Indent with tabs, or with spaces.
    pub tabs: Option<bool>,
    /// Spaces of one level.
    pub size: Option<u8>,
    /// End every line in CRLF, or in LF. Only for the whole document.
    pub crlf: Option<bool>,
}

impl FormatStyle {
    /// One level of indentation; `own` is the file's.
    pub(crate) fn unit(self, own: Option<&str>) -> String {
        let own = own.unwrap_or("  ");
        if self.tabs.unwrap_or(own.contains('\t')) {
            return "\t".into();
        }
        match self.size.filter(|&size| size > 0) {
            Some(size) => " ".repeat(size.into()),
            None if own.contains('\t') => "  ".into(),
            None => own.into(),
        }
    }

    pub(crate) fn eol(self) -> Option<&'static str> {
        self.crlf.map(|crlf| if crlf { "\r\n" } else { "\n" })
    }
}

/// `text` with `eol` at every line end. XML reads all of them the same.
pub(crate) fn with_line_ends(text: &str, eol: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['\r', '\n']) {
        out.push_str(&rest[..at]);
        out.push_str(eol);
        let end = if rest[at..].starts_with("\r\n") { 2 } else { 1 };
        rest = &rest[at + end..];
    }
    out + rest
}

/// How the new white space is written.
#[derive(Debug)]
pub(crate) struct Style<'a> {
    /// One level of indentation.
    pub unit: &'a str,
    /// The line ending of a new line.
    pub eol: &'a str,
}

/// The whole document, whose Nodes `nodes` are.
pub(crate) fn document(text: &str, nodes: &[Node], format: SourceFormat, style: Style) -> String {
    let mut out = Writer::new(text, format, style, "");
    let (Some(first), Some(last)) = (nodes.first(), nodes.last()) else {
        return text.to_string();
    };
    out.lines(0..first.span.start, "", false);
    out.siblings(nodes, "", Content::of(nodes, false), Flow::of(format));
    out.lines(content_end(text, last)..text.len(), "", false);
    out.out
}

/// The text of the siblings `range` at `parent_path`, from the first to the
/// last. They keep the indentation the first line has.
pub(crate) fn part(doc: Doc, parent_path: &[usize], range: Range<usize>, style: Style) -> String {
    let Doc {
        text,
        nodes,
        format,
    } = doc;
    let siblings = &edit::children_at(nodes, parent_path)[range];
    let content = content_at(nodes, parent_path);
    let flow = (1..=parent_path.len()).fold(Flow::of(format), |flow, depth| {
        flow.inside(edit::node_at(nodes, &parent_path[..depth]), format)
    });
    let (Some(first), Some(last)) = (siblings.first(), siblings.last()) else {
        return String::new();
    };
    let span = first.span.start..last.span.end;
    // White space at either end belongs to the lines around the part.
    let is_line = |node: &&Node| content != Content::Lines || !is_space(node);
    let first = siblings.iter().find(is_line);
    let last = siblings.iter().rfind(is_line);
    let (Some(first), Some(last)) = (first, last) else {
        return text[span].to_string();
    };
    let line = text[..first.span.start].rfind('\n').map_or(0, |i| i + 1);
    let indent = leading_blank(&text[line..first.span.start]);
    let mut out = Writer::new(text, format, style, indent);
    out.copy(span.start..first.span.start);
    if content == Content::Mixed {
        out.copy(first.span.start..content_end(text, last));
    } else {
        out.siblings(siblings, indent, content, flow);
    }
    out.copy(content_end(text, last)..span.end);
    out.out
}

/// Where `node` ends without the white space before the next tag, when it
/// has no end tag of its own: that is part of the lines around it.
fn content_end(text: &str, node: &Node) -> usize {
    match is_left_open(node) && !is_kept_to_end(node) {
        true => node.span.start + text[node.span.clone()].trim_ascii_end().len(),
        false => node.span.end,
    }
}

/// Whether white space at the end of `node` is content.
fn is_kept_to_end(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Element { preserves, .. } => {
            let last = node.children.last();
            is_left_open(node) && (*preserves == Some(true) || last.is_some_and(is_kept_to_end))
        }
        NodeKind::Leaf(LeafKind::Text { cdata: false, .. }) => false,
        NodeKind::Leaf(_) => edit::is_unended(node),
    }
}

/// One level of indentation as most children in the document have it, in the
/// parts that **Format** writes. `None` when no child is deeper than its
/// parent.
pub(crate) fn common_unit<'a>(text: &'a str, nodes: &[Node]) -> Option<&'a str> {
    /// `outer` is the indentation of the line the parent starts, if it does.
    fn count<'a>(
        text: &'a str,
        siblings: &[Node],
        (outer, preserved): (Option<&str>, bool),
        mut at: usize,
        units: &mut HashMap<&'a str, (usize, Reverse<usize>)>,
    ) {
        let content = Content::of(siblings, preserved);
        if content == Content::Mixed {
            return;
        }
        for node in siblings.iter().filter(|node| !is_space(node)) {
            let gap = &text[at.min(node.span.start)..node.span.start];
            let line = gap.rfind('\n').map(|newline| &gap[newline + 1..]);
            let indent = line.filter(|line| leading_blank(line).len() == line.len());
            let unit = outer.and_then(|outer| indent?.strip_prefix(outer));
            if let Some(unit) = unit.filter(|unit| !unit.is_empty()) {
                if content == Content::Lines {
                    let place = Reverse(units.len());
                    units.entry(unit).or_insert((0, place)).0 += 1;
                }
            }
            if let NodeKind::Element { .. } = node.kind {
                let inside = project::preserves_space(node, preserved);
                let start = tag_spans(node).0.end;
                count(text, &node.children, (indent, inside), start, units);
            }
            at = content_end(text, node);
        }
    }
    let mut units = HashMap::new();
    for node in nodes {
        let inside = project::preserves_space(node, false);
        if let NodeKind::Element { .. } = node.kind {
            let start = tag_spans(node).0.end;
            count(text, &node.children, (Some(""), inside), start, &mut units);
        }
    }
    // Of two that are as common, the first.
    let best = units.into_iter().max_by_key(|&(_, count)| count);
    best.map(|(unit, _)| unit)
}

struct Writer<'a> {
    text: &'a str,
    format: SourceFormat,
    style: Style<'a>,
    /// The indentation of the first line, which is not in `out`.
    first: &'a str,
    /// Nothing from here on is written yet: see [`content_end`].
    limit: usize,
    out: String,
}

impl<'a> Writer<'a> {
    fn new(text: &'a str, format: SourceFormat, style: Style<'a>, first: &'a str) -> Self {
        Self {
            text,
            format,
            style,
            first,
            limit: text.len(),
            out: String::new(),
        }
    }

    fn copy(&mut self, range: Range<usize>) {
        let end = range.end.min(self.limit);
        self.out.push_str(&self.text[range.start.min(end)..end]);
    }

    /// Writes the white space `gap` as layout: its line breaks, then
    /// `indent` when there is one. Without any, `needed` adds one.
    fn lines(&mut self, gap: Range<usize>, indent: &str, needed: bool) {
        let range = gap.clone();
        let gap = &self.text[gap];
        let kept = gap.trim_ascii_end().len();
        if kept > 0 {
            // An HTML end tag that closes nothing.
            self.copy(range.start..range.start + kept);
            return self.lines(range.start + kept..range.end, indent, kept < gap.len());
        }
        for line in gap.split_inclusive('\n').filter(|l| l.ends_with('\n')) {
            let crlf = line.ends_with("\r\n");
            self.out.push_str(if crlf { "\r\n" } else { "\n" });
        }
        if !gap.contains('\n') {
            if !needed {
                return;
            }
            self.out.push_str(self.style.eol);
        }
        self.out.push_str(indent);
    }

    /// Writes the white space `gap` between two Nodes, or a Node and a tag
    /// around it; whether one of them `is_block`. Adds a line break only
    /// where no reader sees it.
    fn break_line(&mut self, gap: Range<usize>, indent: &str, flow: Flow, is_block: bool) {
        let needed = flow != Flow::Page || is_block || !gap.is_empty();
        self.lines(gap, indent, needed);
    }

    /// Writes `siblings`, which stand in `content`, from the first that is
    /// not layout to the last.
    fn siblings(&mut self, siblings: &[Node], indent: &str, content: Content, flow: Flow) {
        let mut before: Option<&Node> = None;
        for (index, node) in siblings.iter().enumerate() {
            if content == Content::Lines && is_space(node) {
                continue;
            }
            if let Some(before) = before {
                let gap = content_end(self.text, before)..node.span.start;
                let stays = content != Content::Lines
                    || is_kept_to_end(before)
                    || edit::is_trailing_comment(siblings, index, self.text);
                match stays {
                    true => self.copy(gap),
                    false => {
                        let is_block = is_block(before) || is_block(node);
                        self.break_line(gap, indent, flow, is_block);
                    }
                }
            }
            before = Some(node);
            match &node.kind {
                NodeKind::Element { .. } if content == Content::Preserved => {
                    // It stays where it is, so its line tells how deep.
                    let line = self.out.rfind('\n').map(|i| &self.out[i + 1..]);
                    let indent = line.map_or(self.first, leading_blank).to_string();
                    self.element(node, &indent, true, flow);
                }
                NodeKind::Element { .. } if content == Content::Mixed => {
                    self.copy(node.span.start..content_end(self.text, node));
                }
                NodeKind::Element { .. } => self.element(node, indent, false, flow),
                NodeKind::Leaf(LeafKind::Text { cdata: false, .. }) if content == Content::Text => {
                    self.without_line_end_spaces(node.span.clone());
                }
                NodeKind::Leaf(_) => self.copy(node.span.clone()),
            }
        }
    }

    /// Writes `node` up to its [`content_end`]. `around`: whether white space
    /// is content where it is; `flow`: whether a reader sees it there.
    fn element(&mut self, node: &Node, indent: &str, around: bool, flow: Flow) {
        let limit = std::mem::replace(&mut self.limit, content_end(self.text, node));
        self.limit = self.limit.min(limit);
        self.element_to_limit(node, indent, around, flow);
        self.limit = limit;
    }

    fn element_to_limit(&mut self, node: &Node, indent: &str, around: bool, flow: Flow) {
        let (open, close) = tag_spans(node);
        let content = Content::of(&node.children, project::preserves_space(node, around));
        if content == Content::Mixed {
            return self.copy(node.span.clone());
        }
        self.copy(open.clone());
        let flow = flow.inside(node, self.format);
        let mut children = node.children.iter();
        let is_line = |child: &&Node| content != Content::Lines || !is_space(child);
        if let Some(first) = children.find(is_line) {
            let last = children.rfind(is_line).unwrap_or(first);
            let after = content_end(self.text, last)..close.start;
            if content == Content::Lines {
                let inner = format!("{indent}{}", self.style.unit);
                // The ends of a button are those of its line.
                let is_edge = is_block(node) || tag_is(node, "button");
                let before = open.end..first.span.start;
                self.break_line(before, &inner, flow, is_edge || is_block(first));
                self.siblings(&node.children, &inner, content, flow);
                if is_kept_to_end(last) || is_left_open(node) {
                    self.copy(after);
                } else {
                    self.break_line(after, indent, flow, is_edge || is_block(last));
                }
            } else {
                self.copy(open.end..first.span.start);
                self.siblings(&node.children, indent, content, flow);
                self.copy(after);
            }
        } else if self.text[open.end..close.start].contains('\n') && !is_left_open(node) {
            self.lines(open.end..close.start, indent, false);
        } else {
            // Spaces on one line are content.
            self.copy(open.end..close.start);
        }
        self.copy(close);
    }

    fn without_line_end_spaces(&mut self, mut range: Range<usize>) {
        range.end = range.end.min(self.limit);
        for line in self.text[range].split_inclusive('\n') {
            let (content, end) = match line.strip_suffix("\r\n") {
                Some(content) => (content, "\r\n"),
                None => match line.strip_suffix('\n') {
                    Some(content) => (content, "\n"),
                    None => (line, ""),
                },
            };
            self.out.push_str(match end {
                "" => content,
                _ => content.trim_end_matches([' ', '\t']),
            });
            self.out.push_str(end);
        }
    }
}

fn tag_is(node: &Node, name: &str) -> bool {
    matches!(&node.kind, NodeKind::Element { tag, .. } if tag.eq_ignore_ascii_case(name))
}

/// Plain text of only what XML calls white space: a no-break space is not.
fn is_space(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Leaf(LeafKind::Text {
            cdata: false,
            content,
            ..
        }) => content.bytes().all(|b| b.is_ascii_whitespace()),
        _ => false,
    }
}

/// The spaces and tabs `line` starts with.
fn leading_blank(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}
