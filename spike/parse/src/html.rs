//! SyntaxKind + parser for the spike HTML profile. Throwaway; see
//! docs/plan/2026-11-30-o4-spike.md.
//!
//! Scope decision: this builds a *literal* lossless CST — it mirrors exactly the
//! start/end tags present in the source, with no HTML5 "insertion mode" behaviour
//! (no implicit `<html>`/`<head>`/`<body>`, no foster parenting, no adoption agency,
//! no auto-closing on an unexpected start tag such as `<p>One<p>Two`). Tag
//! tokenization (raw text/RCDATA elements, character references, bogus comments,
//! ...) is delegated to the `html5gum` crate, which is WHATWG-conformant; we only
//! do the (simplified) tree building on top of its token stream. Every token's
//! `html5gum` span is copied verbatim from the source, so round-trip is exact by
//! construction regardless of how (im)precisely we nest it.

use html5gum::emitters::default::{DefaultEmitter, Token};
use html5gum::Tokenizer;
use rowan::{GreenNode, GreenNodeBuilder, Language};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
#[allow(non_camel_case_types)]
pub enum HtmlKind {
    // Tokens (leaves) — one per html5gum token, raw source bytes.
    TEXT_TOKEN,
    START_TAG_TOKEN,
    END_TAG_TOKEN,
    COMMENT_TOKEN,
    DOCTYPE_TOKEN,
    PI_TOKEN,
    // Nodes.
    DOCUMENT,
    ELEMENT, // wraps START_TAG_TOKEN + children (+ END_TAG_TOKEN if matched); void/
             // self-closing elements wrap just the START_TAG_TOKEN.
}
use HtmlKind::*;

impl From<HtmlKind> for rowan::SyntaxKind {
    fn from(kind: HtmlKind) -> Self {
        Self(kind as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HtmlLang {}
impl Language for HtmlLang {
    type Kind = HtmlKind;
    fn kind_from_raw(raw: rowan::SyntaxKind) -> HtmlKind {
        assert!(raw.0 <= ELEMENT as u16);
        unsafe { std::mem::transmute::<u16, HtmlKind>(raw.0) }
    }
    fn kind_to_raw(kind: HtmlKind) -> rowan::SyntaxKind {
        kind.into()
    }
}

pub type HtmlSyntaxNode = rowan::SyntaxNode<HtmlLang>;

const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

pub struct HtmlParseResult {
    pub green: GreenNode,
}

struct Frame {
    name: String,
    checkpoint: rowan::Checkpoint,
}

pub fn parse(src: &str) -> HtmlParseResult {
    let mut builder: GreenNodeBuilder = GreenNodeBuilder::new();
    builder.start_node(DOCUMENT.into());

    let mut emitter: DefaultEmitter<usize> = DefaultEmitter::new_with_span();
    emitter.naively_switch_states(true);
    let tokenizer = Tokenizer::new_with_emitter(src, emitter);

    let mut stack: Vec<Frame> = Vec::new();
    let token_text = |r: std::ops::Range<usize>| -> &str { &src[r] };

    let mut last_end: usize = 0usize;

    for result in tokenizer {
        let tok: Token<usize> = match result {
            Ok(t) => t,
            Err(e) => match e {}, // Infallible for &str input
        };

        // html5gum does not emit a structural token for bytes consumed by a tag,
        // comment, doctype, or PI that is truncated by EOF (e.g. "<di", "</b test",
        // "<!doctype html><script></SCRIPT "): only an Error token is produced, with
        // no span covering those bytes. Catch up on any such gap so every byte still
        // lands in the tree (round trip stays exact; the dangling fragment is kept
        // as plain text, which is the closest available SyntaxKind for it).
        let span: Option<(usize, usize)> = match &tok {
            Token::StartTag(t) => Some((t.span.start, t.span.end)),
            Token::EndTag(t) => Some((t.span.start, t.span.end)),
            Token::String(t) => Some((t.span.start, t.span.end)),
            Token::Comment(t) => Some((t.span.start, t.span.end)),
            Token::Doctype(t) => Some((t.span.start, t.span.end)),
            Token::ProcessingInstruction(t) => Some((t.span.start, t.span.end)),
            Token::Error(_) => None,
        };
        if let Some((start, end)) = span {
            if start > last_end {
                builder.token(TEXT_TOKEN.into(), token_text(last_end..start));
            }
            last_end = last_end.max(end);
        }
        match tok {
            Token::StartTag(t) => {
                let name = String::from_utf8_lossy(&t.name).to_lowercase();
                let text = token_text(t.span.start..t.span.end);
                let is_container = !(t.self_closing || VOID_ELEMENTS.contains(&name.as_str()));
                let checkpoint = builder.checkpoint();
                builder.token(START_TAG_TOKEN.into(), text);
                if is_container {
                    stack.push(Frame { name, checkpoint });
                } else {
                    builder.start_node_at(checkpoint, ELEMENT.into());
                    builder.finish_node();
                }
            }
            Token::EndTag(t) => {
                let name = String::from_utf8_lossy(&t.name).to_lowercase();
                let text = token_text(t.span.start..t.span.end);
                if let Some(pos) = stack.iter().rposition(|f| f.name == name) {
                    // Close every open element from the top down to (and including) the
                    // matched one. Elements popped without their own end tag (e.g. the
                    // first <p> in "<p>One<p>Two") are implicitly closed here: a
                    // literal-mirroring choice, not real HTML5 auto-close semantics.
                    while stack.len() > pos + 1 {
                        let f = stack.pop().unwrap();
                        builder.start_node_at(f.checkpoint, ELEMENT.into());
                        builder.finish_node();
                    }
                    let f = stack.pop().unwrap();
                    builder.token(END_TAG_TOKEN.into(), text);
                    builder.start_node_at(f.checkpoint, ELEMENT.into());
                    builder.finish_node();
                } else {
                    // Stray end tag, no matching open element: keep its bytes, attached
                    // to whatever is currently open (or the document root).
                    builder.token(END_TAG_TOKEN.into(), text);
                }
            }
            Token::String(t) => {
                builder.token(TEXT_TOKEN.into(), token_text(t.span.start..t.span.end));
            }
            Token::Comment(t) => {
                builder.token(COMMENT_TOKEN.into(), token_text(t.span.start..t.span.end));
            }
            Token::Doctype(t) => {
                builder.token(DOCTYPE_TOKEN.into(), token_text(t.span.start..t.span.end));
            }
            Token::ProcessingInstruction(t) => {
                builder.token(PI_TOKEN.into(), token_text(t.span.start..t.span.end));
            }
            Token::Error(_) => {} // diagnostics only; every byte is still covered by some
                                   // other token above, round trip is unaffected.
        }
    }

    if last_end < src.len() {
        builder.token(TEXT_TOKEN.into(), token_text(last_end..src.len()));
    }

    // EOF: close whatever is still open, in literal source order (innermost first).
    while let Some(f) = stack.pop() {
        builder.start_node_at(f.checkpoint, ELEMENT.into());
        builder.finish_node();
    }

    builder.finish_node();
    HtmlParseResult {
        green: builder.finish(),
    }
}
