//! SyntaxKind + parser for the spike Markdown (CommonMark) profile. Throwaway;
//! see docs/plan/2026-11-30-o4-spike.md.
//!
//! Tokenization and block/inline structure come from `pulldown-cmark`'s offset
//! iterator (`Parser::into_offset_iter`), which pairs every `Event` with the
//! exact byte range it came from. Node kinds are named after the CommonMark
//! reference implementation's XML vocabulary (`cmark -t xml`; see
//! `cmark_node_get_type_string` in commonmark/cmark's `src/node.c`): `document`,
//! `paragraph`, `heading`, `block_quote`, `code_block`, `html_block`, `list`,
//! `item`, `emph`, `strong`, `link`, `image`, and the leaf kinds `text`, `code`,
//! `softbreak`, `linebreak`, `thematic_break`, `html_inline`. A handful of
//! `pulldown-cmark` events are gated behind extension `Options` this profile
//! never enables (GFM tables/strikethrough, footnotes, definition lists, the
//! math and superscript/subscript extensions) — they have no place in core
//! CommonMark XML; mapped to plausible names for match exhaustiveness only,
//! never produced against this corpus, never exercised.
//!
//! Like the XML and HTML profiles, this is a *literal* lossless CST: no
//! attribute-level structure (a link's destination/title, a heading's level,
//! a list's bullet-vs-ordered marker are all recoverable from the literal
//! source bytes, not split into their own nodes). `pulldown-cmark`'s offset
//! ranges cover each block/inline's own content but not the markup around it
//! (`#`, `>`, list markers, code fence delimiters, blank lines between
//! blocks): any such gap between consecutive event ranges is folded in
//! verbatim as `MARKUP_TOKEN`, a tagy-specific leaf kind with no CommonMark
//! XML equivalent, so round trip stays exact regardless.

use pulldown_cmark::{Event, Options, Parser, Tag};
use rowan::{GreenNode, GreenNodeBuilder, Language};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
#[allow(non_camel_case_types)]
pub enum MdKind {
    // Tokens (leaves) — one per non-container `Event`, raw source bytes.
    TEXT_TOKEN,
    CODE_TOKEN,
    HTML_TOKEN,         // one `Event::Html` line inside an `HTML_BLOCK`.
    HTML_INLINE_TOKEN,
    SOFTBREAK_TOKEN,
    LINEBREAK_TOKEN,
    THEMATIC_BREAK_TOKEN,
    MARKUP_TOKEN, // gap bytes no `Event` covers: block/inline markup syntax.
    // Tokens for extension events never produced against this corpus (see
    // module doc comment) — present only so the match below is exhaustive.
    INLINE_MATH_TOKEN,
    DISPLAY_MATH_TOKEN,
    FOOTNOTE_REFERENCE_TOKEN,
    TASK_LIST_MARKER_TOKEN,
    // Nodes.
    DOCUMENT,
    PARAGRAPH,
    HEADING,
    BLOCK_QUOTE,
    CODE_BLOCK,
    HTML_BLOCK,
    LIST,
    ITEM,
    EMPH,
    STRONG,
    LINK,
    IMAGE,
    // Extension nodes, likewise never produced (see module doc comment).
    FOOTNOTE_DEFINITION,
    DEFINITION_LIST,
    DEFINITION_LIST_TITLE,
    DEFINITION_LIST_DEFINITION,
    TABLE,
    TABLE_HEAD,
    TABLE_ROW,
    TABLE_CELL,
    STRIKETHROUGH,
    SUPERSCRIPT,
    SUBSCRIPT,
    METADATA_BLOCK,
}
use MdKind::*;

impl From<MdKind> for rowan::SyntaxKind {
    fn from(kind: MdKind) -> Self {
        Self(kind as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MdLang {}
impl Language for MdLang {
    type Kind = MdKind;
    fn kind_from_raw(raw: rowan::SyntaxKind) -> MdKind {
        assert!(raw.0 <= METADATA_BLOCK as u16);
        unsafe { std::mem::transmute::<u16, MdKind>(raw.0) }
    }
    fn kind_to_raw(kind: MdKind) -> rowan::SyntaxKind {
        kind.into()
    }
}

pub type MdSyntaxNode = rowan::SyntaxNode<MdLang>;

pub struct MdParseResult {
    pub green: GreenNode,
}

fn start_kind(tag: &Tag) -> MdKind {
    match tag {
        Tag::Paragraph => PARAGRAPH,
        Tag::Heading { .. } => HEADING,
        Tag::BlockQuote(_) => BLOCK_QUOTE,
        Tag::CodeBlock(_) => CODE_BLOCK,
        Tag::HtmlBlock => HTML_BLOCK,
        Tag::List(_) => LIST,
        Tag::Item => ITEM,
        Tag::Emphasis => EMPH,
        Tag::Strong => STRONG,
        Tag::Link { .. } => LINK,
        Tag::Image { .. } => IMAGE,
        // Extensions never enabled by this profile's `Options` (see module
        // doc comment) — never actually reached against the corpus.
        Tag::FootnoteDefinition(_) => FOOTNOTE_DEFINITION,
        Tag::DefinitionList => DEFINITION_LIST,
        Tag::DefinitionListTitle => DEFINITION_LIST_TITLE,
        Tag::DefinitionListDefinition => DEFINITION_LIST_DEFINITION,
        Tag::Table(_) => TABLE,
        Tag::TableHead => TABLE_HEAD,
        Tag::TableRow => TABLE_ROW,
        Tag::TableCell => TABLE_CELL,
        Tag::Strikethrough => STRIKETHROUGH,
        Tag::Superscript => SUPERSCRIPT,
        Tag::Subscript => SUBSCRIPT,
        Tag::MetadataBlock(_) => METADATA_BLOCK,
    }
}

pub fn parse(src: &str) -> MdParseResult {
    let mut builder: GreenNodeBuilder = GreenNodeBuilder::new();
    builder.start_node(DOCUMENT.into());

    let mut last_end: usize = 0usize;
    let parser = Parser::new_ext(src, Options::empty());

    for (event, range) in parser.into_offset_iter() {
        // `pulldown-cmark`'s ranges cover each event's own content but not the
        // markup around/between events (headers' `#`, blockquotes' `>`, list
        // markers, code fences, blank lines between blocks). Fold any such gap
        // in verbatim, attributed to whatever node is currently open, so round
        // trip stays exact regardless of block/inline nesting precision.
        if range.start > last_end {
            builder.token(MARKUP_TOKEN.into(), &src[last_end..range.start]);
        }
        last_end = last_end.max(range.start);

        match event {
            Event::Start(tag) => {
                builder.start_node(start_kind(&tag).into());
            }
            Event::End(_tag_end) => {
                if range.end > last_end {
                    builder.token(MARKUP_TOKEN.into(), &src[last_end..range.end]);
                }
                builder.finish_node();
                last_end = last_end.max(range.end);
            }
            Event::Text(_) => {
                builder.token(TEXT_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            Event::Code(_) => {
                builder.token(CODE_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            Event::Html(_) => {
                builder.token(HTML_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            Event::InlineHtml(_) => {
                builder.token(HTML_INLINE_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            Event::SoftBreak => {
                builder.token(SOFTBREAK_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            Event::HardBreak => {
                builder.token(LINEBREAK_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            Event::Rule => {
                builder.token(THEMATIC_BREAK_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            // Extensions never enabled by this profile's `Options` (see
            // module doc comment) — never actually reached against the
            // corpus.
            Event::InlineMath(_) => {
                builder.token(INLINE_MATH_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            Event::DisplayMath(_) => {
                builder.token(DISPLAY_MATH_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            Event::FootnoteReference(_) => {
                builder.token(FOOTNOTE_REFERENCE_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
            Event::TaskListMarker(_) => {
                builder.token(TASK_LIST_MARKER_TOKEN.into(), &src[range.clone()]);
                last_end = last_end.max(range.end);
            }
        }
    }

    if last_end < src.len() {
        builder.token(MARKUP_TOKEN.into(), &src[last_end..]);
    }

    builder.finish_node();
    MdParseResult {
        green: builder.finish(),
    }
}
