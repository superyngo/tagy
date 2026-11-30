//! Spike hand-written XML parser: strict + lenient profiles over a rowan CST.
//! Throwaway; see docs/plan/2026-11-30-o4-spike.md step 2.
//!
//! Scope (spike-level, not production): well-formedness only, no DTD validation,
//! no entity-declared WFC tracking, approximate Name-char ranges, internal DTD
//! subset kept as an opaque balanced-bracket span.

use crate::syntax_kind::{SyntaxKind, SyntaxKind::*, SyntaxNode};
use rowan::{GreenNode, GreenNodeBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Strict,
    Lenient,
}

#[derive(Debug, Clone)]
pub struct XmlError {
    pub pos: usize,
    pub message: String,
}

pub struct ParseResult {
    pub green: GreenNode,
    pub errors: Vec<XmlError>,
    /// Strict mode only: true when a well-formedness error forced an early abort.
    pub fatal: bool,
}

pub fn parse(src: &str, mode: Mode) -> ParseResult {
    let mut p = Parser {
        src,
        pos: 0,
        mode,
        builder: GreenNodeBuilder::new(),
        errors: Vec::new(),
        fatal: false,
        open: Vec::new(),
    };
    p.builder.start_node(DOCUMENT.into());
    p.document();
    p.builder.finish_node();
    ParseResult { green: p.builder.finish(), errors: p.errors, fatal: p.fatal }
}

/// Parses `src` as a single **Element** (not a full document: no prolog, no
/// trailing `Misc*`), for partial reparse (docs/plan/2026-11-30-o4-spike.md
/// step 5): `src` is normally not a whole file but one **Element**'s own
/// text, sliced out of a larger document by `crate::edit::reparse`.
pub fn parse_element(src: &str, mode: Mode) -> ParseResult {
    let mut p = Parser {
        src,
        pos: 0,
        mode,
        builder: GreenNodeBuilder::new(),
        errors: Vec::new(),
        fatal: false,
        open: Vec::new(),
    };
    let _ = p.element();
    ParseResult { green: p.builder.finish(), errors: p.errors, fatal: p.fatal }
}

/// `Err(())` only ever means "strict mode must abort now"; lenient mode never
/// returns it (it records the error and recovers instead).
type R = Result<(), ()>;

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    mode: Mode,
    builder: GreenNodeBuilder<'static>,
    errors: Vec<XmlError>,
    fatal: bool,
    /// Stack of open element names, for end-tag matching.
    open: Vec<String>,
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

    fn error(&mut self, message: impl Into<String>) {
        self.errors.push(XmlError { pos: self.pos, message: message.into() });
        if self.mode == Mode::Strict {
            self.fatal = true;
        }
    }

    /// Lenient-only: consume up to (not including) the next byte in `stop_at`,
    /// or to EOF, wrapped as a REPAIR(ERROR_TOKEN).
    fn recover_until(&mut self, stop_at: &[char]) {
        let start = self.pos;
        while let Some(c) = self.rest().chars().next() {
            if stop_at.contains(&c) {
                break;
            }
            self.pos += c.len_utf8();
        }
        if self.pos > start {
            self.builder.start_node(REPAIR.into());
            let text = &self.src[start..self.pos];
            self.builder.token(ERROR_TOKEN.into(), text);
            self.builder.finish_node();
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
        let len = self.take_while_no_consume_ws();
        if len > 0 {
            let text = &self.src[start..start + len];
            self.builder.token(WHITESPACE.into(), text);
        }
    }
    // take_while already advanced self.pos; this helper just mirrors the slice length.
    fn take_while_no_consume_ws(&mut self) -> usize {
        self.take_while(|c| c.is_whitespace())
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
        if self.mode == Mode::Strict {
            return Err(());
        }
        Ok(())
    }

    fn document(&mut self) {
        let looks_like_xml_decl = self.rest().strip_prefix("<?xml").is_some_and(|rest| {
            rest.starts_with('?') || rest.chars().next().is_some_and(|c| c.is_whitespace())
        });
        if looks_like_xml_decl {
            if self.xml_decl().is_err() {
                return;
            }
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
            if self.mode == Mode::Strict {
                return;
            }
            self.recover_until(&['<']);
        }
        if self.starts_with("<") && !self.starts_with("</") {
            if self.element().is_err() {
                return;
            }
        }
        if self.misc_star().is_err() {
            return;
        }
        if !self.eof() {
            self.error("content after the root element");
            if self.mode == Mode::Strict {
                return;
            }
        self.builder.start_node(REPAIR.into());
        while !self.eof() {
            let before = self.pos;
            if self.starts_with("<!--") || self.starts_with("<?") {
                let _ = self.misc();
            } else if self.starts_with("<") && !self.starts_with("</") {
                let _ = self.element();
            } else if !self.starts_with("<") {
                self.recover_until(&['<']);
            }
            if self.pos == before {
                // A stray end tag or other construct none of the above
                // consumed: force progress so recovery can never loop forever.
                let len = self.rest().chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                let text = &self.src[self.pos..self.pos + len];
                self.builder.token(ERROR_TOKEN.into(), text);
                self.pos += len;
            }
        }
        self.builder.finish_node();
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
                break;
            }
            if !first && !had_ws {
                self.error("missing whitespace before the next attribute");
                if self.mode == Mode::Strict {
                    self.builder.finish_node();
                    return Err(());
                }
            }
            first = false;
            let before = self.pos;
            if self.attribute(&mut seen).is_err() {
                break;
            }
            if self.pos == before {
                // No progress (e.g. a stray quote): skip one char so this
                // loop can never spin forever in lenient mode.
                self.recover_until(&['?', '>']);
                if self.pos == before {
                    let len = self.rest().chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                    self.pos += len;
                }
            }
        }
        if self.starts_with("?>") {
            self.bump_literal(QUESTION_R_ANGLE, "?>");
        } else if self.mode == Mode::Strict {
            self.builder.finish_node();
            return Err(());
        }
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
            if self.mode == Mode::Strict {
                self.builder.finish_node();
                return Err(());
            }
        }
        seen.push(name);
        self.whitespace();
        if self.starts_with("=") {
            self.bump_literal(EQ, "=");
        } else {
            self.error("expected '=' in attribute");
            self.builder.finish_node();
            return if self.mode == Mode::Strict { Err(()) } else { Ok(()) };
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
                            self.error("'<' is not allowed in an attribute value");
                            if self.mode == Mode::Strict {
                                return Err(());
                            }
                            self.pos += 1;
                        }
                        Some('&') => {
                            let ref_start = self.pos;
                            self.pos += 1;
                            if !self.reference_body() {
                                self.error("'&' must start a character or entity reference");
                                if self.mode == Mode::Strict {
                                    return Err(());
                                }
                                self.pos = ref_start + 1;
                            } else if self.fatal {
                                return Err(());
                            }
                        }
                        Some(c) => {
                            if !is_xml_char(c) {
                                self.error("character not allowed in XML");
                                if self.mode == Mode::Strict {
                                    return Err(());
                                }
                            }
                            self.pos += c.len_utf8();
                        }
                    }
                }
                if self.rest().chars().next() == Some(q) {
                    self.pos += 1;
                    let text = &self.src[start..self.pos];
                    self.builder.token(STRING.into(), text);
                    Ok(())
                } else {
                    self.error("unterminated attribute value");
                    let text = &self.src[start..self.pos];
                    self.builder.token(ERROR_TOKEN.into(), text);
                    if self.mode == Mode::Strict { Err(()) } else { Ok(()) }
                }
            }
            _ => {
                self.error("attribute value must be quoted");
                if self.mode == Mode::Strict {
                    return Err(());
                }
                // Repair: capture the bare token and re-emit it quoted.
                let start = self.pos;
                self.take_while(|c| !c.is_whitespace() && c != '>' && c != '/');
                let raw = &self.src[start..self.pos];
                self.builder.start_node(REPAIR.into());
                self.builder.token(ERROR_TOKEN.into(), raw);
                let synthetic = format!("\"{raw}\"");
                self.builder.token(STRING.into(), &synthetic);
                self.builder.finish_node();
                Ok(())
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
                break;
            }
            if self.starts_with("--") && !self.starts_with("-->") {
                self.error("'--' is not allowed inside a comment");
                if self.mode == Mode::Strict {
                    self.builder.finish_node();
                    return Err(());
                }
            }
            self.pos += self.rest().chars().next().unwrap().len_utf8();
        }
        if self.pos > start {
            self.builder.token(COMMENT_TEXT.into(), &self.src[start..self.pos]);
        }
        if self.starts_with("-->") {
            self.bump_literal(DASH_DASH_R_ANGLE, "-->");
        } else if self.mode == Mode::Strict {
            self.builder.finish_node();
            return Err(());
        }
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
            if self.mode == Mode::Strict {
                self.builder.finish_node();
                return Err(());
            }
        }
        let start = self.pos;
        loop {
            if self.starts_with("?>") || self.eof() {
                break;
            }
            self.pos += self.rest().chars().next().unwrap().len_utf8();
        }
        if self.pos > start {
            self.builder.token(PI_TEXT.into(), &self.src[start..self.pos]);
        }
        if self.starts_with("?>") {
            self.bump_literal(QUESTION_R_ANGLE, "?>");
        } else {
            self.error("unterminated processing instruction");
            if self.mode == Mode::Strict {
                self.builder.finish_node();
                return Err(());
            }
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
                    self.builder.token(DOCTYPE_INNER.into(), &self.src[start..self.pos]);
                }
                if self.starts_with("]") {
                    self.bump_literal(R_BRACKET, "]");
                } else {
                    self.error("unterminated internal DTD subset");
                    if self.mode == Mode::Strict {
                        self.builder.finish_node();
                        return Err(());
                    }
                }
            } else if self.starts_with(">") {
                break;
            } else if self.eof() {
                self.error("unterminated DOCTYPE declaration");
                self.builder.finish_node();
                return if self.mode == Mode::Strict { Err(()) } else { Ok(()) };
            } else {
                // SYSTEM/PUBLIC external id literals: consume as opaque text.
                let start = self.pos;
                self.take_while(|c| c != '[' && c != '>');
                if self.pos > start {
                    self.builder.token(ERROR_TOKEN.into(), &self.src[start..self.pos]);
                }
            }
        }
        if self.starts_with(">") {
            self.bump_literal(R_ANGLE, ">");
        }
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
                let start = self.pos;
                self.pos += 4;
                while !self.eof() && !self.starts_with("-->") {
                    self.pos += self.rest().chars().next().unwrap().len_utf8();
                }
                if self.starts_with("-->") {
                    self.pos += 3;
                }
                let _ = start;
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
                if self.mode == Mode::Strict {
                    self.builder.start_node_at(checkpoint, START_TAG.into());
                    self.builder.finish_node();
                    self.builder.start_node_at(checkpoint, ELEMENT.into());
                    self.builder.finish_node();
                    return Err(());
                }
            }
            first = false;
            let before = self.pos;
            if self.attribute(&mut seen).is_err() {
                self.builder.start_node_at(checkpoint, START_TAG.into());
                self.builder.finish_node();
                self.builder.start_node_at(checkpoint, ELEMENT.into());
                self.builder.finish_node();
                return Err(());
            }
            if self.pos == before {
                // attribute() made no progress (e.g. invalid name char): resync.
                self.error("unexpected character in start tag");
                if self.mode == Mode::Strict {
                    self.builder.start_node_at(checkpoint, START_TAG.into());
                    self.builder.finish_node();
                    self.builder.start_node_at(checkpoint, ELEMENT.into());
                    self.builder.finish_node();
                    return Err(());
                }
                self.recover_until(&['>', '/']);
                if self.pos == before {
                    break; // truly stuck; let the outer EOF/'>' check end this loop
                }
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
            return if self.mode == Mode::Strict { Err(()) } else { Ok(()) };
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

    /// Parses element content until a matching (or best-effort recovered)
    /// end tag for `name`, which must be on top of `self.open`.
    fn content(&mut self, name: &str) -> R {
        loop {
            if self.eof() {
                self.error(format!("unexpected end of document, expected </{name}>"));
                if self.mode == Mode::Strict {
                    return Err(());
                }
                self.synthesize_close(name);
                return Ok(());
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
                    // Closes an ancestor: close `name` (and anything between)
                    // implicitly, then let the ancestor consume this end tag.
                    self.error(format!("expected </{name}>, found </{end_name}>"));
                    if self.mode == Mode::Strict {
                        return Err(());
                    }
                    self.synthesize_close(name);
                    return Ok(());
                } else {
                    self.error(format!("end tag </{end_name}> does not match any open element"));
                    if self.mode == Mode::Strict {
                        return Err(());
                    }
                    // Stray end tag: consume and discard it, keep going.
                    self.builder.start_node(REPAIR.into());
                    self.pos = save;
                    self.pos += 2;
                    self.take_while(is_name_char);
                    self.whitespace();
                    if self.starts_with(">") {
                        self.pos += 1;
                    }
                    let text = &self.src[save..self.pos];
                    // Re-borrow as ERROR_TOKEN (text already consumed above; rebuild span).
                    let _ = text;
                    self.builder.token(ERROR_TOKEN.into(), &self.src[save..self.pos]);
                    self.builder.finish_node();
                    continue;
                }
            }
            if self.starts_with("<![CDATA[") {
                self.cdata()?;
                continue;
            }
            if self.starts_with("<!--") {
                self.comment()?;
                continue;
            }
            if self.starts_with("<?") {
                self.pi()?;
                continue;
            }
            if self.starts_with("<") {
                self.element()?;
                continue;
            }
            self.char_data()?;
        }
    }

    fn synthesize_close(&mut self, name: &str) {
        self.builder.start_node(REPAIR.into());
        let synthetic = format!("</{name}>");
        self.builder.token(END_TAG.into(), &synthetic);
        self.builder.finish_node();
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
            if self.mode == Mode::Strict {
                self.builder.finish_node();
                return Err(());
            }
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
            self.builder.token(CDATA_TEXT.into(), &self.src[start..self.pos]);
        }
        if self.starts_with("]]>") {
            self.bump_literal(BRACKET_BRACKET_R_ANGLE, "]]>");
        } else {
            self.error("unterminated CDATA section");
            if self.mode == Mode::Strict {
                self.builder.finish_node();
                return Err(());
            }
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
                    let ref_start = self.pos;
                    self.pos += 1;
                    let ok = self.reference_body();
                    if !ok {
                        self.error("'&' must start a character or entity reference");
                        if self.mode == Mode::Strict {
                            return Err(());
                        }
                        self.pos = ref_start + 1; // treat the '&' itself as a literal char
                    } else if self.fatal {
                        return Err(());
                    }
                }
                Some(']') if self.starts_with("]]>") => {
                    self.error("']]>' is not allowed in character data");
                    if self.mode == Mode::Strict {
                        return Err(());
                    }
                    self.pos += 1;
                }
                Some(c) => {
                    if !is_xml_char(c) {
                        self.error("character not allowed in XML");
                        if self.mode == Mode::Strict {
                            return Err(());
                        }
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
    /// Advances `self.pos` past the full reference and returns true on success,
    /// leaving `self.pos` unchanged (at the char after '&') on failure.
    fn reference_body(&mut self) -> bool {
        let after_amp = self.pos;
        if self.rest().starts_with('#') {
            self.pos += 1;
            let hex = self.rest().starts_with('x');
            if hex {
                self.pos += 1;
            }
            let digits_start = self.pos;
            let digits = self.take_while(|c| if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() });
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

#[allow(dead_code)]
pub fn syntax_node(green: GreenNode) -> SyntaxNode {
    SyntaxNode::new_root(green)
}
