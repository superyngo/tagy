//! Markdown parser: CommonMark, with what GitHub adds to it.
//!
//! `pulldown-cmark` says what is where; the Nodes are made straight from
//! that, without a syntax tree. What no Node holds, the marks and the blank
//! lines, is only in the text. Names are those of **CommonMark XML**
//! (`docs/plan/2026-12-25-markdown-plan.md`, Behavior). Every text parses.

use crate::tree::node::{DeclarationKind, LeafKind, Node, NodeId, NodeKind};
use pulldown_cmark::{BrokenLink, CodeBlockKind, Event, LinkType, Options, Parser, Tag};
use std::ops::Range;

/// How many Elements can be inside each other: the walks over the tree call
/// themselves for each level. What is deeper is text of the last.
const MAX_DEPTH: usize = super::xml::MAX_DEPTH;

const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_FOOTNOTES);

/// The Nodes of `text`, and the next never-yet-used id.
pub fn parse(text: &str) -> (Vec<Node>, u32) {
    let mut nodes = parse_at(
        text,
        &Place {
            is_start: true,
            link: &|_| None,
            footnotes: Vec::new(),
        },
    );
    let mut next_id = 0;
    number(&mut nodes, &mut next_id);
    (nodes, next_id)
}

/// Where a part of a document stands, which is whole blocks at the top level.
pub struct Place<'a> {
    /// Whether it is the start: **Front matter** can be there.
    pub is_start: bool,
    /// The address and the title that the rest of the document gives this
    /// name.
    pub link: &'a dyn Fn(&str) -> Option<Link>,
    /// The footnotes that are defined in the rest of the document.
    pub footnotes: Vec<&'a str>,
}

type Link = (String, String);

/// Like [`parse`], for a part; the ids are only placeholders.
pub fn parse_at(text: &str, place: &Place) -> Vec<Node> {
    let front = front_matter(text).filter(|_| place.is_start);
    let start = front.as_ref().map_or(0, |node| node.span.end);
    // Without its definition a footnote is a text. The comment keeps what
    // comes after from being a part of the last definition.
    let mut before: String = (place.footnotes.iter())
        .map(|label| format!("[^{label}]: a\n\n"))
        .collect();
    let mut nodes = if before.is_empty() {
        blocks(&text[start..], place.link)
    } else {
        before.push_str("<!---->\n\n");
        let mut nodes = blocks(&format!("{before}{}", &text[start..]), place.link);
        nodes.drain(..nodes.partition_point(|node| node.span.end <= before.len()));
        nodes
    };
    let by = start as isize - before.len() as isize;
    if by != 0 {
        nodes.iter_mut().for_each(|node| node.shift(by));
    }
    nodes.splice(0..0, front);
    nodes
}

/// The name in a link definition, as [`folded`], and what it stands for.
pub fn definition_of(text: &str) -> Option<(String, Link)> {
    let parser = Parser::new_ext(text, OPTIONS);
    let mut found = parser.reference_definitions().iter();
    let found = found.next().map(|(label, found)| {
        let title = found.title.as_deref().unwrap_or_default();
        (folded(label), (found.dest.to_string(), title.to_string()))
    });
    found
}

/// Names that are the same for Markdown are the same text.
pub fn folded(label: &str) -> String {
    let words: Vec<_> = label.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// `text` with a `\` before each mark in it.
pub fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_punctuation() && !matches!(c, '/' | ':' | '.' | ',' | '-' | '?' | '=' | '%') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The lines of `text`, with their ends: `\n`, `\r\n` or `\r`.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let end = rest.find(['\n', '\r']).map_or(rest.len(), |at| {
            at + if rest[at..].starts_with("\r\n") { 2 } else { 1 }
        });
        let (line, after) = rest.split_at(end);
        rest = after;
        (!line.is_empty()).then_some(line)
    })
}

/// Where the line starts that `at` is on.
pub fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind(['\n', '\r']).map_or(0, |at| at + 1)
}

/// What the lines after the one of `at` start with in the same block: the
/// marks of quotes, and spaces in place of all others.
pub fn prefix_at(text: &str, at: usize) -> String {
    let start = line_start(text, at);
    let marks = text[start..at].chars();
    marks
        .map(|c| {
            if matches!(c, '>' | ' ' | '\t') {
                c
            } else {
                ' '
            }
        })
        .collect()
}

/// As much as a wide window can show of a row.
const PREVIEW: usize = 200;

/// The beginning of the text in `node`, in one line and without the marks.
pub fn preview(node: &Node) -> String {
    let mut out = String::new();
    add_words(node, &mut out, &mut { PREVIEW });
    out.truncate(out.trim_end().len());
    out
}

/// Whether there is room for more; `left` counts the letters.
fn add_words(node: &Node, out: &mut String, left: &mut usize) -> bool {
    let space = |out: &mut String| {
        if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    };
    match &node.kind {
        NodeKind::Leaf(LeafKind::Text { content, .. }) => {
            for c in content.chars() {
                if *left == 0 {
                    return false;
                }
                *left -= 1;
                match c.is_whitespace() {
                    true => space(out),
                    false => out.push(c),
                }
            }
        }
        NodeKind::Leaf(_) => {}
        // `<b>` is a mark too.
        NodeKind::Element { tag, .. } if tag == "html_inline" => {}
        NodeKind::Element { tag, .. } => {
            let is_apart = is_block(tag) || tag == "linebreak";
            if is_apart {
                space(out);
            }
            if !node
                .children
                .iter()
                .all(|child| add_words(child, out, left))
            {
                return false;
            }
            if is_apart {
                space(out);
            }
        }
    }
    true
}

/// The mark at the start of an item.
pub fn mark_of(item: &str) -> &str {
    let end = item.find(['-', '+', '*', '.', ')']).map_or(0, |at| at + 1);
    &item[..end]
}

/// `block` with `prefix` before each line but the first.
pub fn indented(block: &str, prefix: &str) -> String {
    let mut out = String::with_capacity(block.len());
    for (index, line) in lines(block).enumerate() {
        out.push_str(match line.trim().is_empty() {
            _ if index == 0 => "",
            true => prefix.trim_end(),
            false => prefix,
        });
        out.push_str(line);
    }
    out
}

/// `block` without the `prefix` that stands before each line but the first.
/// A line can have less of it.
pub fn dedented(block: &str, prefix: &str) -> String {
    let mut out = String::with_capacity(block.len());
    for (index, line) in lines(block).enumerate() {
        out.push_str(match index {
            0 => line,
            _ => without_prefix(line, prefix),
        });
    }
    out
}

fn without_prefix<'a>(line: &'a str, prefix: &str) -> &'a str {
    let mut rest = line;
    let mut skip = 0;
    for mark in prefix.chars() {
        if mark == '>' {
            match rest.trim_start_matches([' ', '\t']).strip_prefix('>') {
                Some(after) => rest = after,
                None => return rest,
            }
            skip = 0;
        } else if skip > 0 {
            skip -= 1;
        } else if let Some(after) = rest.strip_prefix(' ') {
            rest = after;
        } else if let Some(after) = rest.strip_prefix('\t') {
            // As wide as four spaces.
            rest = after;
            skip = 3;
        }
    }
    rest
}

/// `block` as a quote.
pub fn quoted(block: &str) -> String {
    let mut out = String::with_capacity(block.len() + block.len() / 8);
    for line in lines(block) {
        out.push_str(if line.trim().is_empty() { ">" } else { "> " });
        out.push_str(line);
    }
    out
}

/// What is in the quote `block`.
pub fn unquoted(block: &str) -> String {
    let lines = lines(block).map(|line| match line.trim_start().strip_prefix('>') {
        Some(rest) => rest.strip_prefix(' ').unwrap_or(rest),
        None => line,
    });
    lines.collect()
}

/// Whether it is the tag of an Element on its own lines.
pub fn is_block(tag: &str) -> bool {
    matches!(
        tag,
        "block_quote"
            | "code_block"
            | "footnote_definition"
            | "heading"
            | "html_block"
            | "item"
            | "list"
            | "paragraph"
            | "table"
            | "table_cell"
            | "table_header"
            | "table_row"
            | "thematic_break"
    )
}

/// Whether blocks stand in it.
pub fn is_container(tag: &str) -> bool {
    matches!(tag, "block_quote" | "footnote_definition" | "item" | "list")
}

/// Whether `node` stands in a line. A **Comment** can stand in both ways.
pub fn is_inline(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Element { tag, .. } => !is_block(tag),
        NodeKind::Leaf(kind) => !matches!(kind, LeafKind::Declaration { .. }),
    }
}

/// Whether `node` holds only text and marks inside a line.
pub fn is_line(node: &Node) -> bool {
    let is_own = |child: &Node| match &child.kind {
        NodeKind::Element { tag, .. } => is_block(tag),
        NodeKind::Leaf(_) => false,
    };
    matches!(node.kind, NodeKind::Element { .. }) && !node.children.iter().any(is_own)
}

fn number(nodes: &mut [Node], next_id: &mut u32) {
    for node in nodes {
        node.id = NodeId::new(*next_id);
        *next_id += 1;
        number(&mut node.children, next_id);
    }
}

/// Whether the first line can start **Front matter**.
pub fn opens_front_matter(text: &str) -> bool {
    let line = text.lines().next().unwrap_or_default();
    matches!(line.trim_end(), "---" | "+++")
}

/// The **Front matter** at the very start, if its closing line is there.
fn front_matter(text: &str) -> Option<Node> {
    let mut lines = text.split_inclusive('\n');
    let open = lines.next()?;
    let mark = open.trim_end();
    let kind = match mark {
        "---" => DeclarationKind::YamlFrontMatter,
        "+++" => DeclarationKind::TomlFrontMatter,
        _ => return None,
    };
    let mut at = open.len();
    let close = lines.find(|line| {
        let is_close = line.trim_end() == mark;
        at += if is_close { 0 } else { line.len() };
        is_close
    })?;
    let body = open.len()..open.len() + without_line_end(&text[open.len()..at]).len();
    let span = 0..at + without_line_end(close).len();
    Some(leaf(
        LeafKind::Declaration {
            kind,
            content: text[span.clone()].to_string(),
            span: body,
        },
        span,
    ))
}

fn blocks(src: &str, link: &dyn Fn(&str) -> Option<Link>) -> Vec<Node> {
    let mut link = |broken: BrokenLink| {
        let (address, title) = link(&broken.reference)?;
        Some((address.into(), title.into()))
    };
    let parser = Parser::new_with_broken_link_callback(src, OPTIONS, Some(&mut link));
    let found = parser.reference_definitions().iter();
    let mut definitions: Vec<_> = found.map(|(_, found)| found.span.clone()).collect();
    definitions.sort_by_key(|span| span.start);
    let mut builder = Builder {
        src,
        open: vec![Open::new(element("", Vec::new(), 0..src.len()))],
        too_deep: 0,
        quotes: 0,
    };
    for (event, span) in parser.into_offset_iter() {
        builder.event(event, span);
    }
    let root = builder.open.pop().expect("the document is never closed");
    with_definitions(src, 0..src.len(), root.node.children, &definitions, 0)
}

/// An Element whose content is being read.
struct Open {
    node: Node,
    /// The lines of a code block or of HTML, without what a quote or an item
    /// puts before them.
    lines: Vec<Range<usize>>,
}

impl Open {
    fn new(node: Node) -> Self {
        Self {
            node,
            lines: Vec::new(),
        }
    }
}

struct Builder<'a> {
    src: &'a str,
    /// The document, and the Elements open in it.
    open: Vec<Open>,
    /// How many Elements are open below the deepest one there is.
    too_deep: usize,
    /// How many of the open ones are quotes.
    quotes: usize,
}

impl Builder<'_> {
    fn event(&mut self, event: Event, span: Range<usize>) {
        match event {
            Event::Start(_) if self.too_deep > 0 || self.open.len() > MAX_DEPTH => {
                self.too_deep += 1;
            }
            Event::Start(tag) => {
                let mut span = span;
                if let Tag::Link { link_type, .. } | Tag::Image { link_type, .. } = &tag {
                    // The parser leaves out the end of `[a][]`.
                    let is_short =
                        matches!(link_type, LinkType::Collapsed | LinkType::CollapsedUnknown);
                    if is_short && self.src[span.end..].starts_with("[]") {
                        span.end += 2;
                    }
                }
                // With tabs, it is said to start one byte too early.
                let parent = &self.top().node;
                let last = parent.children.last();
                let start = last.map_or(parent.span.start, |last| last.span.end);
                span.start = span.start.max(start);
                let (tag, attributes) = tag_and_attributes(tag);
                self.quotes += usize::from(tag == "block_quote");
                self.reach(span.start);
                self.open.push(Open::new(element(tag, attributes, span)));
            }
            Event::End(_) if self.too_deep > 0 => self.too_deep -= 1,
            Event::End(_) => self.close(),
            Event::Text(_) | Event::Html(_) if self.is_raw() => self.top().lines.push(span),
            Event::Text(_) | Event::Html(_) | Event::SoftBreak => self.text(span),
            Event::Code(_) => {
                let raw = &self.src[span.clone()];
                let ticks = raw.len() - raw.trim_start_matches('`').len();
                let mut inner = span.start + ticks..span.end - ticks;
                let code = &self.src[inner.clone()];
                if code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty() {
                    inner = inner.start + 1..inner.end - 1;
                }
                self.leaf_element(("code", Vec::new()), span, inner);
            }
            Event::InlineHtml(_) => match comment(self.src, span.clone()) {
                Some(inner) => {
                    let content = self.written(inner.clone());
                    let comment = LeafKind::Comment {
                        content,
                        span: inner,
                    };
                    self.push(leaf(comment, span));
                }
                None => self.leaf_element(("html_inline", Vec::new()), span.clone(), span),
            },
            Event::HardBreak => self.push(element("linebreak", Vec::new(), span)),
            Event::Rule => {
                let span = self.src_block(span);
                self.push(element("thematic_break", Vec::new(), span));
            }
            Event::FootnoteReference(label) => {
                let label = vec![("label".to_string(), label.to_string())];
                self.push(element("footnote_reference", label, span));
            }
            // It comes inside the paragraph of the item, when there is one.
            Event::TaskListMarker(completed) => {
                let mut open = self.open.iter_mut().rev();
                let item = open.find_map(|open| match &mut open.node.kind {
                    NodeKind::Element {
                        tag, attributes, ..
                    } if tag == "item" => Some(attributes),
                    _ => None,
                });
                if let Some(item) = item {
                    item.push(("completed".to_string(), completed.to_string()));
                }
            }
            // Of extensions that are off.
            Event::InlineMath(_) | Event::DisplayMath(_) => self.text(span),
        }
    }

    fn top(&mut self) -> &mut Open {
        self.open.last_mut().expect("the document is never closed")
    }

    fn is_raw(&self) -> bool {
        let top = self.open.last();
        top.is_some_and(|top| matches!(top.node.tag(), "code_block" | "html_block"))
    }

    /// Something in a line starts at `start`: a line end before it takes in
    /// what a quote or an item puts between them.
    fn reach(&mut self, start: usize) {
        let src = self.src;
        let Some(last) = self.top().node.children.last_mut() else {
            return;
        };
        let is_in_line = match &last.kind {
            NodeKind::Element { tag, .. } => tag == "linebreak",
            NodeKind::Leaf(LeafKind::Text { .. }) => src[last.span.clone()].ends_with(['\n', '\r']),
            NodeKind::Leaf(_) => false,
        };
        // Below a text right in an item, a block can come.
        if is_in_line && last.span.end < start && !src[last.span.end..start].contains(['\n', '\r'])
        {
            last.span.end = start;
        }
    }

    fn push(&mut self, node: Node) {
        self.reach(node.span.start);
        self.top().node.children.push(node);
    }

    /// Adds to the text before it, if there is one.
    fn text(&mut self, mut span: Range<usize>) {
        let src = self.src;
        let parent = &mut self.top().node;
        let from = match parent.children.last_mut() {
            Some(last) if matches!(last.kind, NodeKind::Leaf(LeafKind::Text { .. })) => {
                last.span.end = last.span.end.max(span.end);
                return;
            }
            Some(last) => last.span.end,
            None => parent.span.start,
        };
        // The text of `\*` is said to be `*`.
        if span.start > from && src[..span.start].ends_with('\\') {
            span.start -= 1;
        }
        self.push(text(String::new(), span, false));
    }

    /// An Element with one text, at `inner`.
    fn leaf_element(
        &mut self,
        (tag, attributes): (&'static str, Vec<(String, String)>),
        span: Range<usize>,
        inner: Range<usize>,
    ) {
        let mut node = element(tag, attributes, span);
        if !inner.is_empty() {
            let content = self.written(inner.clone());
            node.children.push(text(content, inner, true));
        }
        finish(&mut node);
        self.push(node);
    }

    fn close(&mut self) {
        let Open { mut node, lines } = self.open.pop().expect("each end has its start");
        if is_block(node.tag()) {
            // A code block can end in blank lines.
            let inside = node.children.last().map_or(0, |child| child.span.end);
            node.span = self.src_block(node.span);
            node.span.end = node.span.end.max(inside);
        }
        for child in &mut node.children {
            if let NodeKind::Leaf(LeafKind::Text { content, span, .. }) = &mut child.kind {
                *span = child.span.clone();
                *content = self.written(span.clone());
            }
        }
        self.quotes -= usize::from(node.tag() == "block_quote");
        if let (Some(first), Some(last)) = (lines.first(), lines.last()) {
            let last = last.start..last.start + without_line_end(&self.src[last.clone()]).len();
            let inner = first.start..last.end.max(first.start);
            node.span.end = node.span.end.max(inner.end);
            let is_comment = node.tag() == "html_block";
            let trimmed = trimmed(self.src, inner.clone());
            match comment(self.src, trimmed.clone()).filter(|_| is_comment) {
                Some(inner) => {
                    let comment = LeafKind::Comment {
                        content: joined(self.src, &lines, inner.clone()),
                        span: inner,
                    };
                    self.push(leaf(comment, trimmed));
                    return;
                }
                None if inner.is_empty() => {}
                None => {
                    let content = joined(self.src, &lines, inner.clone());
                    node.children.push(text(content, inner, true));
                }
            }
        }
        if node.tag() == "table_row" {
            // The parser adds those that are missing.
            let end = node.span.end;
            node.children.retain(|cell| cell.span.start < end);
        }
        if node.tag() == "list" {
            // It is said to go on to the next block, over definitions.
            if let Some(last) = node.children.last() {
                node.span.end = last.span.end;
            }
            let has_paragraph = |item: &Node| item.children.iter().any(|c| c.tag() == "paragraph");
            let is_tight = !node.children.iter().any(has_paragraph);
            if let NodeKind::Element { attributes, .. } = &mut node.kind {
                attributes.push(("tight".to_string(), is_tight.to_string()));
            }
        }
        finish(&mut node);
        self.top().node.children.push(node);
    }

    /// The text at `span`, which stands in lines, without what quotes and
    /// indentation put before each. A quote can leave out its marks.
    fn written(&self, span: Range<usize>) -> String {
        let text = &self.src[span];
        let mut lines = lines(text);
        let mut out = String::with_capacity(text.len());
        out.push_str(lines.next().unwrap_or_default());
        for line in lines {
            let mut line = line.trim_start_matches([' ', '\t']);
            for _ in 0..self.quotes {
                let Some(rest) = line.strip_prefix('>') else {
                    break;
                };
                line = rest.trim_start_matches([' ', '\t']);
            }
            out.push_str(line);
        }
        out
    }

    /// `span` of a block without the line end and the blank lines after it.
    fn src_block(&self, span: Range<usize>) -> Range<usize> {
        let text = &self.src[span.clone()];
        let last = text.trim_end().len();
        let rest = &text[last..];
        let end = rest.find(['\n', '\r']).map_or(text.len(), |at| last + at);
        span.start..span.start + end
    }
}

impl Node {
    /// Empty for a **Leaf node**.
    pub(crate) fn tag(&self) -> &str {
        match &self.kind {
            NodeKind::Element { tag, .. } => tag,
            NodeKind::Leaf(_) => "",
        }
    }
}

fn tag_and_attributes(tag: Tag) -> (&'static str, Vec<(String, String)>) {
    let link = |destination: String, title: &str| {
        let mut attributes = vec![("destination", destination)];
        if !title.is_empty() {
            attributes.push(("title", title.to_string()));
        }
        attributes
    };
    let (tag, attributes) = match tag {
        Tag::Paragraph => ("paragraph", vec![]),
        Tag::Heading { level, .. } => ("heading", vec![("level", (level as usize).to_string())]),
        Tag::BlockQuote(_) => ("block_quote", vec![]),
        Tag::CodeBlock(CodeBlockKind::Fenced(info)) if !info.is_empty() => {
            ("code_block", vec![("info", info.to_string())])
        }
        Tag::CodeBlock(_) => ("code_block", vec![]),
        Tag::HtmlBlock => ("html_block", vec![]),
        Tag::List(None) => ("list", vec![("type", "bullet".to_string())]),
        Tag::List(Some(start)) => (
            "list",
            vec![
                ("type", "ordered".to_string()),
                ("start", start.to_string()),
            ],
        ),
        Tag::Item => ("item", vec![]),
        Tag::FootnoteDefinition(label) => {
            ("footnote_definition", vec![("label", label.to_string())])
        }
        Tag::Table(_) => ("table", vec![]),
        Tag::TableHead => ("table_header", vec![]),
        Tag::TableRow => ("table_row", vec![]),
        Tag::TableCell => ("table_cell", vec![]),
        Tag::Emphasis => ("emph", vec![]),
        Tag::Strong => ("strong", vec![]),
        Tag::Strikethrough => ("strikethrough", vec![]),
        Tag::Link {
            link_type,
            dest_url,
            title,
            ..
        } => {
            let is_email = link_type == LinkType::Email;
            let scheme = if is_email { "mailto:" } else { "" };
            ("link", link(format!("{scheme}{dest_url}"), &title))
        }
        Tag::Image {
            dest_url, title, ..
        } => ("image", link(dest_url.to_string(), &title)),
        // Of extensions that are off.
        Tag::DefinitionList
        | Tag::DefinitionListTitle
        | Tag::DefinitionListDefinition
        | Tag::Superscript
        | Tag::Subscript
        | Tag::MetadataBlock(_) => ("paragraph", vec![]),
    };
    let attributes = attributes.into_iter();
    (
        tag,
        attributes
            .map(|(name, value)| (name.into(), value))
            .collect(),
    )
}

fn element(tag: &str, attributes: Vec<(String, String)>, span: Range<usize>) -> Node {
    let kind = NodeKind::Element {
        tag: tag.to_string(),
        attributes,
        // The tag itself is not written anywhere.
        open_tag_name_span: span.start..span.start,
        close_tag_name_span: None,
        empty: true,
        preserves: matches!(tag, "code" | "code_block" | "html_block" | "html_inline")
            .then_some(true),
        open_tag_span: span.clone(),
    };
    node(kind, span)
}

fn leaf(kind: LeafKind, span: Range<usize>) -> Node {
    node(NodeKind::Leaf(kind), span)
}

fn text(content: String, span: Range<usize>, preserved: bool) -> Node {
    let kind = LeafKind::Text {
        content,
        cdata: false,
        preserved,
        span: span.clone(),
    };
    leaf(kind, span)
}

fn node(kind: NodeKind, span: Range<usize>) -> Node {
    Node {
        id: NodeId::new(0),
        found: Default::default(),
        kind,
        children: Vec::new(),
        span,
    }
}

/// Sets what depends on the children of an Element: what is before the first
/// is its open tag.
fn finish(node: &mut Node) {
    let first = node.children.first().map(|child| child.span.start);
    if let NodeKind::Element {
        empty,
        open_tag_span,
        ..
    } = &mut node.kind
    {
        *empty = first.is_none();
        *open_tag_span = node.span.start..first.unwrap_or(node.span.end);
    }
}

/// Where the text of the comment is, when `span` is one and nothing else.
fn comment(src: &str, span: Range<usize>) -> Option<Range<usize>> {
    let inner = src[span.clone()].strip_prefix("<!--")?;
    let is_whole = inner.find("-->")? == inner.len() - 3;
    is_whole.then(|| span.start + 4..span.end - 3)
}

fn trimmed(src: &str, span: Range<usize>) -> Range<usize> {
    let text = &src[span.clone()];
    let end = span.start + text.trim_end().len();
    end - text.trim().len()..end
}

fn without_line_end(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

/// What of `lines` is in `span`. A `\r` is left out of them.
fn joined(src: &str, lines: &[Range<usize>], span: Range<usize>) -> String {
    let mut out = String::with_capacity(span.len());
    let mut at = span.start;
    for line in lines {
        let start = line.start.clamp(at, span.end);
        if src[at..start].starts_with('\r') {
            out.push('\r');
        }
        at = line.end.clamp(start, span.end);
        out.push_str(&src[start..at]);
    }
    out
}

/// Puts the link `definitions` between `nodes`, the children of an Element
/// at `span` or the document. The parser says nothing of a second definition
/// with the same name.
fn with_definitions(
    src: &str,
    span: Range<usize>,
    nodes: Vec<Node>,
    definitions: &[Range<usize>],
    depth: usize,
) -> Vec<Node> {
    debug_assert!(depth <= MAX_DEPTH);
    let mut out = Vec::with_capacity(nodes.len());
    let mut at = span.start;
    let mut left = definitions;
    let before = |out: &mut Vec<Node>, gap: Range<usize>, left: &mut &[Range<usize>]| {
        let count = left.partition_point(|span| span.start < gap.end);
        let (here, rest) = left.split_at(count);
        *left = rest;
        let mut at = gap.start;
        for span in here {
            second_definitions(src, at..span.start.max(at), out);
            out.push(definition(src, span.clone()));
            at = span.end;
        }
        second_definitions(src, at..gap.end.max(at), out);
    };
    for mut node in nodes {
        before(&mut out, at..node.span.start, &mut left);
        at = node.span.end;
        if is_container(node.tag()) {
            let count = left.partition_point(|span| span.start < at);
            let (inside, rest) = left.split_at(count);
            left = rest;
            let children = std::mem::take(&mut node.children);
            // The mark of an item or a footnote is no part of what is in it.
            let mark = match node.tag() {
                "item" => Some(['-', '+', '*', '.', ')'].as_slice()),
                "footnote_definition" => Some([':'].as_slice()),
                _ => None,
            };
            let mut inner = node.span.clone();
            let mark = mark.and_then(|mark| src[inner.clone()].find(mark));
            inner.start += mark.map_or(0, |at| at + 1);
            node.children = with_definitions(src, inner, children, inside, depth + 1);
            finish(&mut node);
        }
        out.push(node);
    }
    before(&mut out, at..span.end, &mut left);
    out
}

fn definition(src: &str, span: Range<usize>) -> Node {
    let span = trimmed(src, span);
    let kind = LeafKind::Declaration {
        kind: DeclarationKind::LinkDefinition,
        content: lines(&src[span.clone()])
            .enumerate()
            .map(|(line, text)| match line {
                0 => text,
                _ => text.trim_start_matches([' ', '\t', '>']),
            })
            .collect(),
        span: span.clone(),
    };
    leaf(kind, span)
}

/// Adds the link definitions in `gap`, where no Node is.
fn second_definitions(src: &str, gap: Range<usize>, out: &mut Vec<Node>) {
    // Where each line starts and ends, without the marks before it.
    let mut lines = Vec::new();
    let mut at = gap.start;
    for line in self::lines(&src[gap]) {
        let start = line.trim_start_matches([' ', '\t', '>']);
        lines.push(at + line.len() - start.len()..at + line.len());
        at += line.len();
    }
    let mut next = 0;
    while next < lines.len() {
        let is_start = |line: &Range<usize>| src[line.clone()].starts_with('[');
        let rest = &lines[next..];
        if !is_start(&rest[0]) {
            next += 1;
            continue;
        }
        // One mostly ends before the next `[`, but its address can start so.
        let mut ends = (1..rest.len()).filter(|&line| is_start(&rest[line]));
        let ends = [ends.next(), ends.next()].map(|end| end.unwrap_or(rest.len()));
        let length = ends.iter().find_map(|&end| {
            let text: String = rest[..end].iter().map(|line| &src[line.clone()]).collect();
            let parser = Parser::new_ext(&text, OPTIONS);
            let mut found = parser.reference_definitions().iter();
            let found = found.next().map(|(_, found)| found.span.clone());
            found
                .map(|span| trimmed(&text, span.clone()))
                .filter(|span| span.start == 0)
                .map(|span| text[span].lines().count())
        });
        if let Some(length) = length {
            out.push(definition(src, rest[0].start..rest[length - 1].end));
        }
        next += length.unwrap_or(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Nodes, each after two spaces per level.
    fn tree(src: &str) -> String {
        fn walk(nodes: &[Node], depth: usize, out: &mut String) {
            for node in nodes {
                out.push_str(&"  ".repeat(depth));
                let line = match &node.kind {
                    NodeKind::Element {
                        tag, attributes, ..
                    } => attributes.iter().fold(tag.clone(), |line, (name, value)| {
                        format!("{line} {name}={value}")
                    }),
                    NodeKind::Leaf(LeafKind::Text { content, .. }) => format!("{content:?}"),
                    NodeKind::Leaf(LeafKind::Comment { content, .. }) => format!("#{content:?}"),
                    NodeKind::Leaf(LeafKind::Declaration { kind, content, .. }) => {
                        format!("{kind:?} {content:?}")
                    }
                };
                out.push_str(&line);
                out.push('\n');
                walk(&node.children, depth + 1, out);
            }
        }
        let nodes = parse(src).0;
        check(src, &nodes);
        let mut out = String::new();
        walk(&nodes, 0, &mut out);
        out
    }

    /// Fails where a place is wrong: each Node is inside its parent and after
    /// its sibling, each line of a text ends as the line in the file, and
    /// between blocks is nothing but blanks and the marks of quotes.
    fn check(src: &str, nodes: &[Node]) {
        fn walk(src: &str, parent: &Range<usize>, tag: &str, nodes: &[Node]) {
            let mut at = parent.start;
            for (index, node) in nodes.iter().enumerate() {
                let span = &node.span;
                assert!(
                    at <= span.start && span.start <= span.end && span.end <= parent.end,
                    "{span:?} after {at} in {parent:?} {tag}: {node:?}"
                );
                let gap = &src[at..span.start];
                let is_between = index > 0 && !tag.starts_with("table");
                assert!(
                    !is_between || gap.trim_matches([' ', '\t', '\r', '\n', '>']).is_empty(),
                    "{gap:?} before {node:?}"
                );
                if let NodeKind::Leaf(kind) = &node.kind {
                    let (content, inner) = match kind {
                        LeafKind::Text { content, span, .. }
                        | LeafKind::Comment { content, span } => (content, span),
                        LeafKind::Declaration { content, .. } => (content, span),
                    };
                    let raw = &src[inner.clone()];
                    let same = raw.split('\n').count() == content.split('\n').count()
                        && (raw.split('\n').zip(content.split('\n')))
                            .all(|(raw, line)| raw.ends_with(line));
                    assert!(same, "{content:?} is not {raw:?}");
                }
                walk(src, span, node.tag(), &node.children);
                at = span.end;
            }
        }
        walk(src, &(0..src.len()), "", nodes);
    }

    #[test]
    fn blocks_and_lines_have_the_names_of_commonmark_xml() {
        let src = "# A *b*\n\nc\nd **e** `f` <i>\n\n***\n\n![g](h \"i\")\n\n1. j\n2. k\n\n    l\n";
        let expected = r#"heading level=1
  "A "
  emph
    "b"
paragraph
  "c\nd "
  strong
    "e"
  " "
  code
    "f"
  " "
  html_inline
    "<i>"
thematic_break
paragraph
  image destination=h title=i
    "g"
list type=ordered start=1 tight=false
  item
    paragraph
      "j"
  item
    paragraph
      "k"
    paragraph
      "l"
"#;
        assert_eq!(tree(src), expected);
    }

    #[test]
    fn what_github_adds() {
        let src = "|a|b|\n|-|-|\n|c|`d`|\n\n- [x] e\n- [ ] ~~f~~\n\ng[^1]\n\n[^1]: h\n";
        let expected = r#"table
  table_header
    table_cell
      "a"
    table_cell
      "b"
  table_row
    table_cell
      "c"
    table_cell
      code
        "d"
list type=bullet tight=true
  item completed=true
    "e"
  item completed=false
    strikethrough
      "f"
paragraph
  "g"
  footnote_reference label=1
footnote_definition label=1
  paragraph
    "h"
"#;
        assert_eq!(tree(src), expected);
        let short = tree("|a|b|\n|-|-|\n|c|\n");
        assert_eq!(short.matches("table_cell").count(), 3);
        assert!(tree("- [x] a\n\n- b\n").contains("  item completed=true\n    paragraph"));
    }

    #[test]
    fn front_matter_is_one_declaration() {
        let src = "---\na: 1\n---\n# b\n";
        let nodes = parse(src).0;
        let NodeKind::Leaf(LeafKind::Declaration { kind, span, .. }) = &nodes[0].kind else {
            panic!("no Declaration: {nodes:?}");
        };
        assert_eq!(*kind, DeclarationKind::YamlFrontMatter);
        assert_eq!(&src[span.clone()], "a: 1");
        assert_eq!(&src[nodes[0].span.clone()], "---\na: 1\n---");
        assert_eq!(&src[nodes[1].span.clone()], "# b");
        assert!(tree("+++\r\na=1\r\n+++").starts_with("TomlFrontMatter"));
        assert!(tree("---\n---\n").starts_with("YamlFrontMatter"));
        assert!(tree("---\na: 1\n").starts_with("thematic_break"));
        assert!(tree("a\n\n---\nb\n---\n").starts_with("paragraph"));
    }

    #[test]
    fn link_definitions_and_comments_have_a_row() {
        assert!(tree("[a]: b\n\n- [a]: c\n").ends_with("  item\n    LinkDefinition \"[a]: c\"\n"));
        let src = "[a]: b\n[A]: c\n\n> [d]: e\n> [a][] \n\n<!-- f\ng -->\nh <!--i-->\n\n<p>j</p>\n";
        let expected = r##"LinkDefinition "[a]: b"
LinkDefinition "[A]: c"
block_quote
  LinkDefinition "[d]: e"
  paragraph
    link destination=b
      "a"
#" f\ng "
paragraph
  "h "
  #"i"
html_block
  "<p>j</p>"
"##;
        assert_eq!(tree(src), expected);
    }

    /// What a quote or an item puts before each line is not part of a text.
    #[test]
    fn a_text_in_a_quote_or_an_item_has_only_its_own_lines() {
        assert_eq!(
            tree("> a\n> b *c*\n> d\ne\n"),
            "block_quote\n  paragraph\n    \"a\\nb \"\n    emph\n      \"c\"\n    \"\\nd\\ne\"\n"
        );
        assert_eq!(
            tree("- a\n\n  ```x\n  b\n\n    c\n  ```\n"),
            "list type=bullet tight=false\n  item\n    paragraph\n      \"a\"\n    code_block info=x\n      \"b\\n\\n  c\"\n"
        );
        let text = tree("> > a\n> **b**");
        assert!(text.contains("\"a\\n\"\n      strong"), "{text}");
    }

    #[test]
    fn text_stays_as_written() {
        assert_eq!(
            tree("\\*a\\* &amp; *\\_*"),
            "paragraph\n  \"\\\\*a\\\\* &amp; \"\n  emph\n    \"\\\\_\"\n"
        );
    }

    #[test]
    fn a_line_is_closed_and_blocks_are_open() {
        let is_line = |src: &str| super::is_line(&parse(src).0[0]);
        assert!(is_line("# a *b*") && is_line("```\na\n```"));
        assert!(!is_line("- a") && !is_line("> a") && !is_line("|a|\n|-|"));
        let item = |src: &str| super::is_line(&parse(src).0[0].children[0]);
        assert!(item("- a") && !item("- a\n  - b"));
    }

    #[test]
    fn any_text_parses() {
        assert_eq!(tree(""), "");
        assert_eq!(tree(" \n\t\n"), "");
        for src in [
            "- ```\n\n",
            "> [x]: y\n> [X]:\n> z\n>\n> a\n",
            "1.\n[s]:'\n=",
            "- ",
            "-\n\n\n# a",
            "```",
            "```\n\n\n",
            ">",
            "a\\",
            "[a]:",
            "<!--",
            "|",
            "\r",
            "[s]: q\n>\r>\r[s]: q",
            "a\r\nb\r\n",
        ] {
            tree(src);
        }
        let deep = ">".repeat(MAX_DEPTH + 50) + " a";
        check(&deep, &parse(&deep).0);
        let lists = (0..1200).map(|depth| "  ".repeat(depth) + "- a\n");
        let lists: String = lists.collect();
        check(&lists, &parse(&lists).0);
    }
}
