//! Strict-mode XML lexer/parser over a rowan CST.
//!
//! Ported from `spike/parse/src/xml.rs`'s strict profile. The spike's lenient
//! profile, `Repair` healing, and error recovery are explicitly out of scope
//! for M1 (see `docs/plan/2026-12-07-tagy-core-m1-plan.md`, Task 2 and "Not in
//! M1") — a file that does not parse is a hard load error here, not a
//! proposal. Well-formedness only: no DTD validation, no entity-declared WFC
//! tracking, approximate Name-char ranges, internal DTD subset (and any
//! SYSTEM/PUBLIC external id) kept as an opaque span.

use super::{SyntaxKind, SyntaxKind::*, SyntaxNode};
use rowan::{GreenNode, GreenNodeBuilder};

/// A well-formedness error that aborted the parse.
#[derive(Debug, Clone)]
pub struct XmlError {
    pub pos: usize,
    pub message: String,
}

pub struct ParseResult {
    pub green: GreenNode,
    /// `Some` when a well-formedness error forced an early abort; the partial
    /// tree in `green` still accounts for every byte consumed so far.
    pub error: Option<XmlError>,
}

pub fn parse(src: &str) -> ParseResult {
    parse_within(src, MAX_DEPTH)
}

/// Like [`parse`], for a part of a document: up to `max_depth` levels.
pub fn parse_within(src: &str, max_depth: usize) -> ParseResult {
    let mut p = Parser::new(src, max_depth);
    p.builder.start_node(DOCUMENT.into());
    p.document();
    p.builder.finish_node();
    ParseResult {
        green: p.builder.finish(),
        error: p.error,
    }
}

/// Why `src` cannot stand inside `depth` Elements, or `None` when it can.
pub fn content_error(src: &str, depth: usize) -> Option<String> {
    let mut p = Parser::new(src, MAX_DEPTH.saturating_sub(depth));
    p.builder.start_node(DOCUMENT.into());
    while !p.eof() {
        if p.starts_with("</") {
            let end = src[p.pos..].find('>').map_or(src.len(), |i| p.pos + i + 1);
            return Some(format!("{} closes nothing here", &src[p.pos..end]));
        }
        if p.content_item().is_err() {
            break;
        }
    }
    p.error.map(|e| e.message)
}

/// Whether `s` is a whole Name: a tag or an Attribute name.
pub fn is_name(s: &str) -> bool {
    s.starts_with(is_name_start) && s.chars().all(is_name_char)
}

#[allow(dead_code)]
pub fn syntax_node(green: GreenNode) -> SyntaxNode {
    SyntaxNode::new_root(green)
}

/// How many Elements can be inside each other. The parser and the walks over
/// the tree call themselves for each level; without a limit a file, or a
/// paste, could use up the stack.
pub const MAX_DEPTH: usize = 1000;

type R = Result<(), ()>;

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    builder: GreenNodeBuilder<'static>,
    error: Option<XmlError>,
    /// Stack of open element names, for end-tag matching.
    open: Vec<String>,
    max_depth: usize,
}

fn is_name_start(c: char) -> bool {
    unicode_ident::is_xid_start(c) || c == '_' || c == ':'
}
fn is_name_char(c: char) -> bool {
    is_name_start(c) || unicode_ident::is_xid_continue(c) || c == '-' || c == '.' || c == '\u{B7}'
}

/// XML 1.0 `Char`: excludes most C0 controls, surrogates (impossible in a
/// Rust `char` anyway), and the noncharacters U+FFFE/U+FFFF.
fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r')
        || matches!(c as u32, 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, max_depth: usize) -> Self {
        Self {
            src,
            pos: 0,
            builder: GreenNodeBuilder::new(),
            error: None,
            open: Vec::new(),
            max_depth,
        }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }
    fn eof(&self) -> bool {
        self.pos >= self.src.len()
    }
    fn starts_with(&self, s: &str) -> bool {
        self.rest().starts_with(s)
    }
    fn token(&mut self, kind: SyntaxKind, len: usize) -> &'a str {
        let text = &self.src[self.pos..self.pos + len];
        self.builder.token(kind.into(), text);
        self.pos += len;
        text
    }
    fn bump_literal(&mut self, kind: SyntaxKind, lit: &str) {
        self.token(kind, lit.len());
    }

    /// Records the first well-formedness error only — once one error has
    /// aborted the parse, later positions are unreachable anyway.
    fn error(&mut self, message: impl Into<String>) {
        if self.error.is_none() {
            self.error = Some(XmlError {
                pos: self.pos,
                message: message.into(),
            });
        }
    }

    fn take_while(&mut self, pred: impl Fn(char) -> bool) -> usize {
        let start = self.pos;
        while let Some(c) = self.rest().chars().next() {
            if !pred(c) {
                break;
            }
            self.pos += c.len_utf8();
        }
        self.pos - start
    }

    fn whitespace(&mut self) {
        let start = self.pos;
        let len = self.take_while(|c| c.is_whitespace());
        if len > 0 {
            self.builder
                .token(WHITESPACE.into(), &self.src[start..start + len]);
        }
    }

    fn name(&mut self) -> R {
        let start = self.pos;
        if let Some(c) = self.rest().chars().next() {
            if is_name_start(c) {
                self.pos += c.len_utf8();
                self.take_while(is_name_char);
                let text = &self.src[start..self.pos];
                self.builder.token(NAME.into(), text);
                return Ok(());
            }
        }
        self.error("expected a name");
        Err(())
    }

    fn document(&mut self) {
        let looks_like_xml_decl = self.rest().strip_prefix("<?xml").is_some_and(|rest| {
            rest.starts_with('?') || rest.chars().next().is_some_and(|c| c.is_whitespace())
        });
        if looks_like_xml_decl && self.xml_decl().is_err() {
            return;
        }
        if self.misc_star().is_err() {
            return;
        }
        if self.starts_with("<!DOCTYPE") {
            if self.doctype().is_err() {
                return;
            }
            if self.misc_star().is_err() {
                return;
            }
        }
        if self.eof() {
            self.error("missing root element");
            return;
        }
        if !self.starts_with("<") || self.starts_with("</") {
            self.error("expected the root element");
            return;
        }
        if self.element().is_err() {
            return;
        }
        if self.misc_star().is_err() {
            return;
        }
        if !self.eof() {
            self.error("content after the root element");
        }
    }

    fn xml_decl(&mut self) -> R {
        self.builder.start_node(XML_DECL.into());
        self.bump_literal(L_ANGLE_QUESTION, "<?");
        if self.name().is_err() {
            self.builder.finish_node();
            return Err(());
        } // "xml"
        let mut seen = Vec::new();
        let mut first = true;
        loop {
            let before_ws = self.pos;
            self.whitespace();
            let had_ws = self.pos > before_ws;
            if self.starts_with("?>") {
                break;
            }
            if self.eof() {
                self.error("unterminated XML declaration");
                self.builder.finish_node();
                return Err(());
            }
            if !first && !had_ws {
                self.error("missing whitespace before the next attribute");
                self.builder.finish_node();
                return Err(());
            }
            first = false;
            if self.attribute(&mut seen).is_err() {
                self.builder.finish_node();
                return Err(());
            }
        }
        self.bump_literal(QUESTION_R_ANGLE, "?>");
        self.builder.finish_node();
        Ok(())
    }

    fn attribute(&mut self, seen: &mut Vec<String>) -> R {
        self.builder.start_node(ATTRIBUTE.into());
        let name_start = self.pos;
        if self.name().is_err() {
            self.builder.finish_node();
            return Err(());
        }
        let name = self.src[name_start..self.pos].to_string();
        if seen.contains(&name) {
            self.error(format!("attribute '{name}' appears more than once"));
            self.builder.finish_node();
            return Err(());
        }
        seen.push(name);
        self.whitespace();
        if self.starts_with("=") {
            self.bump_literal(EQ, "=");
        } else {
            self.error("expected '=' in attribute");
            self.builder.finish_node();
            return Err(());
        }
        self.whitespace();
        if self.attr_value().is_err() {
            self.builder.finish_node();
            return Err(());
        }
        self.builder.finish_node();
        Ok(())
    }

    fn attr_value(&mut self) -> R {
        match self.rest().chars().next() {
            Some(q @ ('"' | '\'')) => {
                let start = self.pos;
                self.pos += 1;
                loop {
                    match self.rest().chars().next() {
                        None => break,
                        Some(c) if c == q => break,
                        Some('<') => {
                            self.error("write < as &lt;");
                            return Err(());
                        }
                        Some('&') => {
                            self.pos += 1;
                            if !self.reference_body() {
                                self.error("write & as &amp;");
                                return Err(());
                            }
                            if self.error.is_some() {
                                return Err(());
                            }
                        }
                        Some(c) => {
                            if !is_xml_char(c) {
                                self.error("character not allowed in XML");
                                return Err(());
                            }
                            self.pos += c.len_utf8();
                        }
                    }
                }
                if self.rest().starts_with(q) {
                    self.pos += 1;
                    let text = &self.src[start..self.pos];
                    self.builder.token(STRING.into(), text);
                    Ok(())
                } else {
                    self.error("unterminated attribute value");
                    Err(())
                }
            }
            _ => {
                self.error("attribute value must be quoted");
                Err(())
            }
        }
    }

    fn misc_star(&mut self) -> R {
        loop {
            self.whitespace();
            if self.starts_with("<!--") || self.starts_with("<?") {
                self.misc()?;
            } else {
                return Ok(());
            }
        }
    }

    fn misc(&mut self) -> R {
        if self.starts_with("<!--") {
            self.comment()
        } else if self.starts_with("<?") {
            self.pi()
        } else {
            Ok(())
        }
    }

    fn comment(&mut self) -> R {
        self.builder.start_node(COMMENT.into());
        self.bump_literal(L_ANGLE_BANG_DASH_DASH, "<!--");
        let start = self.pos;
        loop {
            if self.starts_with("-->") {
                break;
            }
            if self.eof() {
                self.error("unterminated comment");
                self.builder.finish_node();
                return Err(());
            }
            if self.starts_with("--") {
                self.error("a comment cannot contain -- or end in -");
                self.builder.finish_node();
                return Err(());
            }
            self.pos += self.rest().chars().next().unwrap().len_utf8();
        }
        if self.pos > start {
            self.builder
                .token(COMMENT_TEXT.into(), &self.src[start..self.pos]);
        }
        self.bump_literal(DASH_DASH_R_ANGLE, "-->");
        self.builder.finish_node();
        Ok(())
    }

    fn pi(&mut self) -> R {
        self.builder.start_node(PI.into());
        self.bump_literal(L_ANGLE_QUESTION, "<?");
        let name_start = self.pos;
        if self.name().is_err() {
            self.builder.finish_node();
            return Err(());
        }
        let target = &self.src[name_start..self.pos];
        if target.eq_ignore_ascii_case("xml") {
            self.error("a PI target of 'xml' (any case) is reserved");
            self.builder.finish_node();
            return Err(());
        }
        let start = self.pos;
        loop {
            if self.starts_with("?>") || self.eof() {
                break;
            }
            self.pos += self.rest().chars().next().unwrap().len_utf8();
        }
        if self.pos > start {
            self.builder
                .token(PI_TEXT.into(), &self.src[start..self.pos]);
        }
        if self.starts_with("?>") {
            self.bump_literal(QUESTION_R_ANGLE, "?>");
        } else {
            self.error("unterminated processing instruction");
            self.builder.finish_node();
            return Err(());
        }
        self.builder.finish_node();
        Ok(())
    }

    fn doctype(&mut self) -> R {
        self.builder.start_node(DOCTYPE_DECL.into());
        self.bump_literal(L_ANGLE_BANG_DOCTYPE, "<!DOCTYPE");
        self.whitespace();
        if self.name().is_err() {
            self.builder.finish_node();
            return Err(());
        }
        loop {
            self.whitespace();
            if self.starts_with("[") {
                self.bump_literal(L_BRACKET, "[");
                let start = self.pos;
                self.skip_balanced_internal_subset();
                if self.pos > start {
                    self.builder
                        .token(DOCTYPE_INNER.into(), &self.src[start..self.pos]);
                }
                if self.starts_with("]") {
                    self.bump_literal(R_BRACKET, "]");
                } else {
                    self.error("unterminated internal DTD subset");
                    self.builder.finish_node();
                    return Err(());
                }
            } else if self.starts_with(">") {
                break;
            } else if self.eof() {
                self.error("unterminated DOCTYPE declaration");
                self.builder.finish_node();
                return Err(());
            } else {
                // SYSTEM/PUBLIC external id literal: opaque text, like the
                // internal subset — no production grammar for it in M1.
                let start = self.pos;
                self.take_while(|c| c != '[' && c != '>');
                if self.pos > start {
                    self.builder
                        .token(DOCTYPE_INNER.into(), &self.src[start..self.pos]);
                }
            }
        }
        self.bump_literal(R_ANGLE, ">");
        self.builder.finish_node();
        Ok(())
    }

    /// Scans an internal DTD subset's contents, honoring nested `[...]`
    /// (conditional sections), quoted literals, comments, and PIs so the
    /// top-level `]` is found correctly. Opaque: no markup-declaration grammar.
    fn skip_balanced_internal_subset(&mut self) {
        let mut depth = 0i32;
        loop {
            if self.eof() {
                return;
            }
            if self.starts_with("<!--") {
                self.pos += 4;
                while !self.eof() && !self.starts_with("-->") {
                    self.pos += self.rest().chars().next().unwrap().len_utf8();
                }
                if self.starts_with("-->") {
                    self.pos += 3;
                }
                continue;
            }
            if self.starts_with("<?") {
                self.pos += 2;
                while !self.eof() && !self.starts_with("?>") {
                    self.pos += self.rest().chars().next().unwrap().len_utf8();
                }
                if self.starts_with("?>") {
                    self.pos += 2;
                }
                continue;
            }
            match self.rest().chars().next() {
                Some(q @ ('"' | '\'')) => {
                    self.pos += 1;
                    self.take_while(|c| c != q);
                    if !self.eof() {
                        self.pos += 1;
                    }
                }
                Some('[') => {
                    depth += 1;
                    self.pos += 1;
                }
                Some(']') => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                    self.pos += 1;
                }
                Some(c) => self.pos += c.len_utf8(),
                None => return,
            }
        }
    }

    fn element(&mut self) -> R {
        if self.open.len() >= self.max_depth {
            self.error(format!("more than {MAX_DEPTH} Elements inside each other"));
            return Err(());
        }
        let checkpoint = self.builder.checkpoint();
        self.bump_literal(L_ANGLE, "<");
        let name_start = self.pos;
        self.name()?;
        let name = self.src[name_start..self.pos].to_string();

        let mut seen = Vec::new();
        let mut first = true;
        loop {
            let before_ws = self.pos;
            self.whitespace();
            let had_ws = self.pos > before_ws;
            if self.starts_with("/>") || self.starts_with(">") || self.eof() {
                break;
            }
            if !first && !had_ws {
                self.error("missing whitespace before the next attribute");
                self.builder.start_node_at(checkpoint, START_TAG.into());
                self.builder.finish_node();
                self.builder.start_node_at(checkpoint, ELEMENT.into());
                self.builder.finish_node();
                return Err(());
            }
            first = false;
            if self.attribute(&mut seen).is_err() {
                self.builder.start_node_at(checkpoint, START_TAG.into());
                self.builder.finish_node();
                self.builder.start_node_at(checkpoint, ELEMENT.into());
                self.builder.finish_node();
                return Err(());
            }
        }
        if self.starts_with("/>") {
            self.bump_literal(SLASH_R_ANGLE, "/>");
            self.builder.start_node_at(checkpoint, EMPTY_TAG.into());
            self.builder.finish_node();
            self.builder.start_node_at(checkpoint, ELEMENT.into());
            self.builder.finish_node();
            return Ok(());
        }
        if self.starts_with(">") {
            self.bump_literal(R_ANGLE, ">");
        } else {
            self.error("unterminated start tag");
            self.builder.start_node_at(checkpoint, START_TAG.into());
            self.builder.finish_node();
            self.builder.start_node_at(checkpoint, ELEMENT.into());
            self.builder.finish_node();
            return Err(());
        }
        self.builder.start_node_at(checkpoint, START_TAG.into());
        self.builder.finish_node(); // START_TAG

        self.builder.start_node_at(checkpoint, ELEMENT.into());
        self.open.push(name.clone());
        if self.content(&name).is_err() {
            self.builder.finish_node();
            return Err(());
        }
        self.builder.finish_node(); // ELEMENT
        Ok(())
    }

    /// Parses element content until a matching end tag for `name`, which must
    /// be on top of `self.open`.
    fn content(&mut self, name: &str) -> R {
        loop {
            if self.eof() {
                self.error(format!("expected </{name}>, found the end of the text"));
                return Err(());
            }
            if self.starts_with("</") {
                let save = self.pos;
                self.pos += 2;
                let name_start = self.pos;
                self.take_while(is_name_char);
                let end_name = self.src[name_start..self.pos].to_string();
                self.pos = save;
                if end_name == name {
                    self.end_tag()?;
                    self.open.pop();
                    return Ok(());
                } else if self.open.iter().rev().any(|n| n == &end_name) {
                    self.error(format!("expected </{name}>, found </{end_name}>"));
                    return Err(());
                } else {
                    self.error(format!(
                        "end tag </{end_name}> does not match any open element"
                    ));
                    return Err(());
                }
            }
            self.content_item()?;
        }
    }

    /// One Element, comment, PI, CDATA section or run of character data.
    fn content_item(&mut self) -> R {
        if self.starts_with("<![CDATA[") {
            self.cdata()
        } else if self.starts_with("<!--") {
            self.comment()
        } else if self.starts_with("<?") {
            self.pi()
        } else if self.starts_with("<") {
            self.element()
        } else {
            self.char_data()
        }
    }

    fn end_tag(&mut self) -> R {
        self.builder.start_node(END_TAG.into());
        self.bump_literal(L_ANGLE_SLASH, "</");
        if self.name().is_err() {
            self.builder.finish_node();
            return Err(());
        }
        self.whitespace();
        if self.starts_with(">") {
            self.bump_literal(R_ANGLE, ">");
        } else {
            self.error("unterminated end tag");
            self.builder.finish_node();
            return Err(());
        }
        self.builder.finish_node();
        Ok(())
    }

    fn cdata(&mut self) -> R {
        self.builder.start_node(CDATA.into());
        self.bump_literal(L_ANGLE_BANG_BRACKET_CDATA, "<![CDATA[");
        let start = self.pos;
        while !self.eof() && !self.starts_with("]]>") {
            self.pos += self.rest().chars().next().unwrap().len_utf8();
        }
        if self.pos > start {
            self.builder
                .token(CDATA_TEXT.into(), &self.src[start..self.pos]);
        }
        if self.starts_with("]]>") {
            self.bump_literal(BRACKET_BRACKET_R_ANGLE, "]]>");
        } else {
            self.error("unterminated CDATA section");
            self.builder.finish_node();
            return Err(());
        }
        self.builder.finish_node();
        Ok(())
    }

    /// Character data up to the next '<'. Bare '&' must start a valid
    /// reference; bare ']]>' is forbidden outside CDATA (WFC).
    fn char_data(&mut self) -> R {
        let start = self.pos;
        loop {
            match self.rest().chars().next() {
                None | Some('<') => break,
                Some('&') => {
                    self.pos += 1;
                    let ok = self.reference_body();
                    if !ok {
                        self.error("write & as &amp;");
                        return Err(());
                    }
                    if self.error.is_some() {
                        return Err(());
                    }
                }
                Some(']') if self.starts_with("]]>") => {
                    self.error("write ]]> as ]]&gt;");
                    return Err(());
                }
                Some(c) => {
                    if !is_xml_char(c) {
                        self.error("character not allowed in XML");
                        return Err(());
                    }
                    self.pos += c.len_utf8();
                }
            }
        }
        if self.pos > start {
            self.builder.token(TEXT.into(), &self.src[start..self.pos]);
        }
        Ok(())
    }

    /// After consuming '&', checks for `#digits;`, `#xhex;`, or `Name;`.
    /// Advances `self.pos` past the full reference and returns true on
    /// success, leaving `self.pos` unchanged (at the char after '&') on
    /// failure.
    fn reference_body(&mut self) -> bool {
        let after_amp = self.pos;
        if self.rest().starts_with('#') {
            self.pos += 1;
            let hex = self.rest().starts_with('x');
            if hex {
                self.pos += 1;
            }
            let digits_start = self.pos;
            let digits = self.take_while(|c| {
                if hex {
                    c.is_ascii_hexdigit()
                } else {
                    c.is_ascii_digit()
                }
            });
            if digits > 0 && self.rest().starts_with(';') {
                let text = &self.src[digits_start..digits_start + digits];
                let value = u32::from_str_radix(text, if hex { 16 } else { 10 }).ok();
                let legal = value.and_then(char::from_u32).is_some_and(is_xml_char);
                self.pos += 1;
                if !legal {
                    self.error("character reference does not resolve to a legal XML character");
                }
                return true;
            }
            self.pos = after_amp;
            return false;
        }
        if let Some(c) = self.rest().chars().next() {
            if is_name_start(c) {
                let name_start = self.pos;
                self.pos += c.len_utf8();
                self.take_while(is_name_char);
                if self.rest().starts_with(';') {
                    self.pos += 1;
                    return true;
                }
                self.pos = name_start;
            }
        }
        self.pos = after_amp;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    fn assert_roundtrip(src: &str) {
        let result = parse(src);
        assert!(
            result.error.is_none(),
            "unexpected parse error: {:?}",
            result.error.map(|e| e.message)
        );
        let node = super::syntax_node(result.green);
        assert_eq!(node.text().to_string(), src);
    }

    #[test]
    fn fixture_basic() {
        assert_roundtrip(include_str!("../../tests/fixtures/basic.xml"));
    }
    #[test]
    fn fixture_crlf() {
        assert_roundtrip(include_str!("../../tests/fixtures/crlf.xml"));
    }
    #[test]
    fn fixture_quoting() {
        assert_roundtrip(include_str!("../../tests/fixtures/quoting.xml"));
    }
    #[test]
    fn fixture_entities() {
        assert_roundtrip(include_str!("../../tests/fixtures/entities.xml"));
    }
    #[test]
    fn fixture_cdata() {
        assert_roundtrip(include_str!("../../tests/fixtures/cdata.xml"));
    }
    #[test]
    fn fixture_declarations() {
        assert_roundtrip(include_str!("../../tests/fixtures/declarations.xml"));
    }

    /// Regression check against the O4 spike's own measurement
    /// (`docs/plan/2026-11-30-o4-spike.md`): the W3C XML Conformance Test
    /// Suite's valid+invalid subset round-trips 100% through strict parsing.
    /// Needs `spike/corpus/xml/` fetched (`spike/corpus/fetch.sh`); not part
    /// of the default test run.
    #[test]
    #[ignore]
    fn conformance_valid_invalid_roundtrip() {
        #[derive(serde::Deserialize)]
        struct Entry {
            path: String,
            #[serde(rename = "type")]
            typ: String,
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spike/corpus/xml");
        let manifest: Vec<Entry> = serde_json::from_str(
            &std::fs::read_to_string(root.join("manifest.json"))
                .expect("read manifest; run spike/corpus/fetch.sh first"),
        )
        .expect("parse manifest");

        let mut total = 0u32;
        let mut ok = 0u32;
        let mut failures = Vec::new();
        for e in &manifest {
            if e.typ != "valid" && e.typ != "invalid" {
                continue;
            }
            let fpath = root.join("xmlconf/xmlconf").join(&e.path);
            let Ok(bytes) = std::fs::read(&fpath) else {
                continue;
            };
            let Ok(src) = String::from_utf8(bytes) else {
                continue;
            };
            total += 1;
            let result = parse(&src);
            let roundtrip_ok = result.error.is_none()
                && super::syntax_node(result.green).text().to_string() == src;
            if roundtrip_ok {
                ok += 1;
            } else {
                failures.push(e.path.clone());
            }
        }
        assert_eq!(
            ok,
            total,
            "{}/{} round-tripped; failures (first 10 of {}): {:?}",
            ok,
            total,
            failures.len(),
            &failures[..failures.len().min(10)]
        );
    }
}
