//! Strict-mode XML lexer/parser over a rowan CST.
//!
//! Ported from `spike/parse/src/xml.rs`'s strict profile. [`faults`] runs the
//! same parser to find every error with its fix, for a **Repair**. Well-formedness only: no DTD validation, no entity-declared WFC
//! tracking, approximate Name-char ranges, internal DTD subset (and any
//! SYSTEM/PUBLIC external id) kept as an opaque span.

use super::{SyntaxKind, SyntaxKind::*, SyntaxNode};
use rowan::{GreenNode, GreenNodeBuilder};
use std::ops::Range;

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

/// One error and the change that takes it away: at the range, this text.
#[derive(Debug, Clone)]
pub struct Fault {
    pub error: XmlError,
    pub fix: (Range<usize>, String),
}

/// Every error in `src` up to the first one with no sure fix, which is the
/// second value. The parser goes on after each as if its fix had been made.
/// The fixes are in source order and do not overlap.
pub fn faults(src: &str) -> (Vec<Fault>, Option<XmlError>) {
    let mut p = Parser::new(src, MAX_DEPTH);
    p.faults = Some(Vec::new());
    p.builder.start_node(DOCUMENT.into());
    p.document();
    (p.faults.unwrap_or_default(), p.error)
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
    /// Set to go on after an error that has a fix. The tree built then is of
    /// no use.
    faults: Option<Vec<Fault>>,
}

/// Whether the text after a `&` makes it a reference, and how long that is.
enum Reference {
    Good(usize),
    /// To a character XML does not allow.
    Bad,
    No,
}

fn reference(rest: &str) -> Reference {
    let Some(len) = rest.find(|c: char| c != '#' && !is_name_char(c)) else {
        return Reference::No;
    };
    if !rest[len..].starts_with(';') {
        return Reference::No;
    }
    let name = &rest[..len];
    let Some(number) = name.strip_prefix('#') else {
        return match is_name(name) {
            true => Reference::Good(len + 1),
            false => Reference::No,
        };
    };
    let (digits, radix) = match number.strip_prefix('x') {
        Some(hex) => (hex, 16),
        None => (number, 10),
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return Reference::No;
    }
    let value = u32::from_str_radix(digits, radix).ok();
    match value.and_then(char::from_u32).is_some_and(is_xml_char) {
        true => Reference::Good(len + 1),
        false => Reference::Bad,
    }
}

/// `raw` between quotes, with what cannot stand there escaped or left out.
fn quoted(raw: &str) -> String {
    let mut out = String::from("\"");
    for (at, c) in raw.char_indices() {
        match c {
            '&' if !matches!(reference(&raw[at + 1..]), Reference::Good(_)) => {
                out.push_str("&amp;")
            }
            c if is_xml_char(c) => out.push(c),
            _ => {}
        }
    }
    out.push('"');
    out
}

/// Whether `wrong` is most likely `right` with a typing error: few letters
/// differ, and more are the same.
fn is_almost(wrong: &str, right: &str) -> bool {
    let (wrong, right): (Vec<char>, Vec<char>) = (wrong.chars().collect(), right.chars().collect());
    if wrong.len().abs_diff(right.len()) > 2 || right.len() > 60 {
        return false;
    }
    let mut row: Vec<usize> = (0..=right.len()).collect();
    for (i, a) in wrong.iter().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], i + 1);
        for (j, b) in right.iter().enumerate() {
            let changed = diagonal + usize::from(a != b);
            diagonal = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(diagonal + 1);
        }
    }
    let distance = row[right.len()];
    distance <= 2 && distance * 2 < right.len()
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
            faults: None,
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

    fn error_at(&mut self, pos: usize, message: impl Into<String>) {
        self.pos = pos;
        self.error(message);
    }

    /// An error at `pos` that `new` in place of `range` takes away. `Ok` when
    /// the parser goes on after errors: as if it were so.
    fn fault(
        &mut self,
        pos: usize,
        message: impl Into<String>,
        range: Range<usize>,
        new: impl Into<String>,
    ) -> R {
        let message = message.into();
        match &mut self.faults {
            Some(faults) => {
                faults.push(Fault {
                    error: XmlError { pos, message },
                    fix: (range, new.into()),
                });
                Ok(())
            }
            None => {
                self.error_at(pos, message);
                Err(())
            }
        }
    }

    /// Where the last thing before `self.pos` ends, blanks left out.
    fn end_before(&self) -> usize {
        self.src[..self.pos]
            .trim_end_matches([' ', '\t', '\r', '\n'])
            .len()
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
        let blank = self.src.len() - self.src.trim_start().len();
        let has_xml_decl = self.src[blank..].strip_prefix("<?xml").is_some_and(|rest| {
            rest.starts_with('?') || rest.chars().next().is_some_and(|c| c.is_whitespace())
        });
        if has_xml_decl {
            let message = "nothing can stand before the XML declaration, not even a space";
            if blank > 0 && self.fault(0, message, 0..blank, "").is_err() {
                return;
            }
            self.pos = blank;
            if self.xml_decl().is_err() {
                return;
            }
        }
        if self.misc_star().is_err() {
            return;
        }
        const DOCTYPE: &str = "<!DOCTYPE";
        let written = self.rest().get(..DOCTYPE.len()).unwrap_or_default();
        if written.eq_ignore_ascii_case(DOCTYPE) {
            let range = self.pos..self.pos + DOCTYPE.len();
            if written != DOCTYPE
                && self
                    .fault(self.pos, "write <!DOCTYPE in capitals", range, DOCTYPE)
                    .is_err()
            {
                return;
            }
            if self.doctype().is_err() {
                return;
            }
            if self.misc_star().is_err() {
                return;
            }
        }
        if self.stray_end_tags().is_err() {
            return;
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
        if self.misc_star().is_err() || self.stray_end_tags().is_err() {
            return;
        }
        if !self.eof() {
            self.error("content after the root element");
        }
    }

    /// End tags beside the root Element: they close nothing.
    fn stray_end_tags(&mut self) -> R {
        while self.starts_with("</") {
            let end = self.pos + self.rest().find('>').map_or(self.rest().len(), |i| i + 1);
            let message = format!("{} closes nothing", &self.src[self.pos..end]);
            self.fault(self.pos, message, self.pos..end, "")?;
            self.pos = end;
            self.misc_star()?;
        }
        Ok(())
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
            if !first && !had_ws && self.no_space().is_err() {
                self.builder.finish_node();
                return Err(());
            }
            first = false;
            if self.attribute(&mut seen, before_ws).is_err() {
                self.builder.finish_node();
                return Err(());
            }
        }
        self.bump_literal(QUESTION_R_ANGLE, "?>");
        self.builder.finish_node();
        Ok(())
    }

    fn no_space(&mut self) -> R {
        let message = "missing whitespace before the next attribute";
        self.fault(self.pos, message, self.pos..self.pos, " ")
    }

    /// `before` is where the space before it starts.
    fn attribute(&mut self, seen: &mut Vec<String>, before: usize) -> R {
        let found = self.faults.as_ref().map_or(0, Vec::len);
        self.builder.start_node(ATTRIBUTE.into());
        let name_start = self.pos;
        if self.name().is_err() {
            self.builder.finish_node();
            return Err(());
        }
        let name = self.src[name_start..self.pos].to_string();
        let again = seen.contains(&name);
        if again && self.faults.is_none() {
            self.error_at(
                name_start,
                format!("attribute '{name}' appears more than once"),
            );
            self.builder.finish_node();
            return Err(());
        }
        let name_end = self.pos;
        self.whitespace();
        let value = if self.starts_with("=") {
            self.bump_literal(EQ, "=");
            self.whitespace();
            self.attr_value()
        } else {
            let pos = self.pos;
            self.pos = name_end;
            let value = format!("=\"{name}\"");
            self.fault(pos, "expected '=' in attribute", name_end..name_end, value)
        };
        self.builder.finish_node();
        value?;
        if again {
            // It goes with whatever is wrong in it.
            if let Some(faults) = &mut self.faults {
                faults.truncate(found);
            }
            let message = format!("attribute '{name}' appears more than once");
            return self.fault(name_start, message, before..self.pos, "");
        }
        seen.push(name);
        Ok(())
    }

    fn attr_value(&mut self) -> R {
        match self.rest().chars().next() {
            Some(q @ ('"' | '\'')) => {
                let start = self.pos;
                self.pos += 1;
                loop {
                    match self.rest().chars().next() {
                        None | Some('<') if self.faults.is_some() && self.unclosed(start, q) => {
                            return Ok(());
                        }
                        None => break,
                        Some(c) if c == q => break,
                        Some('<') => self.escape("write < as &lt;", 1, "&lt;")?,
                        Some('&') => self.reference()?,
                        Some(c) => self.character(c)?,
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
                let start = self.pos;
                let rest = self.rest();
                let mut len = rest
                    .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\''))
                    .unwrap_or(rest.len());
                if rest[..len].ends_with('/') && rest[len..].starts_with('>') {
                    len -= 1;
                }
                let end = start + len;
                let message = "attribute value must be quoted";
                self.fault(start, message, start..end, quoted(&rest[..len]))?;
                self.pos = end;
                Ok(())
            }
        }
    }

    /// Whether the value that starts with the quote `q` at `start` lacks its
    /// other quote, so that it took in the end of its tag. Then puts one
    /// there, and goes on from it.
    fn unclosed(&mut self, start: usize, q: char) -> bool {
        let value = &self.src[start + 1..self.pos];
        let Some(tag_end) = value.find('>') else {
            return false;
        };
        // The next quote then opens another value.
        let rest = self.rest();
        let opens = rest
            .find(q)
            .is_none_or(|i| rest[..i].trim_end().ends_with('='));
        if !opens {
            return false;
        }
        let value = &value[..tag_end];
        let end = start + 1 + value.strip_suffix('/').unwrap_or(value).trim_end().len();
        if let Some(faults) = &mut self.faults {
            faults.retain(|fault| fault.fix.0.start < end);
        }
        self.pos = end;
        self.fault(start, "unterminated attribute value", end..end, q)
            .is_ok()
    }

    /// Takes `len` bytes that have to be written as `new`.
    fn escape(&mut self, message: &str, len: usize, new: &str) -> R {
        self.fault(self.pos, message, self.pos..self.pos + len, new)?;
        self.pos += len;
        Ok(())
    }

    fn character(&mut self, c: char) -> R {
        if !is_xml_char(c) {
            return self.escape("character not allowed in XML", c.len_utf8(), "");
        }
        self.pos += c.len_utf8();
        Ok(())
    }

    /// `&` and what follows.
    fn reference(&mut self) -> R {
        let message = match reference(&self.rest()[1..]) {
            Reference::Good(len) => {
                self.pos += 1 + len;
                return Ok(());
            }
            Reference::Bad => "character reference does not resolve to a legal XML character",
            Reference::No => "write & as &amp;",
        };
        self.escape(message, 1, "&amp;")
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
        let open = self.pos;
        self.bump_literal(L_ANGLE_BANG_DASH_DASH, "<!--");
        let start = self.pos;
        loop {
            if self.starts_with("-->") {
                break;
            }
            if self.eof() {
                self.error_at(open, "unterminated comment");
                self.builder.finish_node();
                return Err(());
            }
            if self.starts_with("--") {
                let rest = self.rest();
                let dashes = rest.len() - rest.trim_start_matches('-').len();
                // The last two belong to the end.
                let (len, new) = match rest[dashes..].starts_with('>') {
                    true => (dashes - 2, "- ".repeat(dashes - 2)),
                    false => (dashes, format!("-{}", " -".repeat(dashes - 1))),
                };
                let message = "a comment cannot contain -- or end in -";
                if self.escape(message, len, &new).is_err() {
                    self.builder.finish_node();
                    return Err(());
                }
                continue;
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
        let open = self.pos;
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
            self.error_at(open, "unterminated processing instruction");
            self.builder.finish_node();
            return Err(());
        }
        self.builder.finish_node();
        Ok(())
    }

    fn doctype(&mut self) -> R {
        self.builder.start_node(DOCTYPE_DECL.into());
        let open = self.pos;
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
                    self.error_at(open, "unterminated internal DTD subset");
                    self.builder.finish_node();
                    return Err(());
                }
            } else if self.starts_with(">") {
                break;
            } else if self.eof() {
                self.error_at(open, "unterminated DOCTYPE declaration");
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
        let open = self.pos;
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
            if self.starts_with("<") && self.faults.is_some() {
                break;
            }
            if !first && !had_ws && self.no_space().is_err() {
                self.builder.start_node_at(checkpoint, START_TAG.into());
                self.builder.finish_node();
                self.builder.start_node_at(checkpoint, ELEMENT.into());
                self.builder.finish_node();
                return Err(());
            }
            first = false;
            if self.attribute(&mut seen, before_ws).is_err() {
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
        } else if self.unclosed_tag("unterminated start tag").is_err() {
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
        if self.content(&name, open).is_err() {
            self.builder.finish_node();
            return Err(());
        }
        self.builder.finish_node(); // ELEMENT
        Ok(())
    }

    /// The `>` is missing at the end of what was read of a tag.
    fn unclosed_tag(&mut self, message: &str) -> R {
        let end = self.end_before();
        self.fault(self.pos, message, end..end, ">")
    }

    /// The end tag of `name`, whose start tag is at `open`, is missing here.
    fn no_end_tag(&mut self, name: &str, open: usize, message: String) -> R {
        if self.faults.is_none() {
            self.error(message);
            return Err(());
        }
        let end = self.end_before();
        let message = format!("<{name}> has no end tag");
        self.fault(open, message, end..end, format!("</{name}>"))?;
        self.open.pop();
        Ok(())
    }

    /// Parses element content until a matching end tag for `name`, which must
    /// be on top of `self.open`. Its start tag is at `open`.
    fn content(&mut self, name: &str, open: usize) -> R {
        loop {
            if self.eof() {
                let message = format!("expected </{name}>, found the end of the text");
                return self.no_end_tag(name, open, message);
            }
            if self.starts_with("</") {
                let save = self.pos;
                self.pos += 2;
                let name_start = self.pos;
                self.take_while(is_name_char);
                let name_range = name_start..self.pos;
                let end_name = self.src[name_range.clone()].to_string();
                self.pos = save;
                if end_name != name {
                    if self.open.iter().rev().any(|n| n == &end_name) {
                        let message = format!("expected </{name}>, found </{end_name}>");
                        return self.no_end_tag(name, open, message);
                    }
                    let message = format!("end tag </{end_name}> does not match any open element");
                    if !end_name.eq_ignore_ascii_case(name) && !is_almost(&end_name, name) {
                        self.stray_end_tag(name_range.end, message)?;
                        continue;
                    }
                    self.fault(save, message, name_range, name)?;
                }
                self.end_tag()?;
                self.open.pop();
                return Ok(());
            }
            self.content_item()?;
        }
    }

    /// Takes an end tag out, up to its `>` if that is all that follows.
    fn stray_end_tag(&mut self, name_end: usize, message: String) -> R {
        let rest = &self.src[name_end..];
        let end = match rest.trim_start().strip_prefix('>') {
            Some(after) => self.src.len() - after.len(),
            None if name_end > self.pos + 2 => name_end,
            None => {
                self.error("expected a name");
                return Err(());
            }
        };
        self.fault(self.pos, message, self.pos..end, "")?;
        self.pos = end;
        Ok(())
    }

    /// One Element, comment, PI, CDATA section or run of character data.
    fn content_item(&mut self) -> R {
        if self.starts_with("<![CDATA[") {
            self.cdata()
        } else if self.starts_with("<!--") {
            self.comment()
        } else if self.starts_with("<?") {
            self.pi()
        } else if self.starts_with("<")
            && !self.rest()[1..].starts_with(|c: char| is_name_start(c) || c == '!')
        {
            self.escape("write < as &lt;", 1, "&lt;")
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
        } else if !(self.eof() || self.starts_with("<"))
            || self.unclosed_tag("unterminated end tag").is_err()
        {
            self.error("unterminated end tag");
            self.builder.finish_node();
            return Err(());
        }
        self.builder.finish_node();
        Ok(())
    }

    fn cdata(&mut self) -> R {
        self.builder.start_node(CDATA.into());
        let open = self.pos;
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
            self.error_at(open, "unterminated CDATA section");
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
                Some('&') => self.reference()?,
                Some(']') if self.starts_with("]]>") => {
                    self.escape("write ]]> as ]]&gt;", 3, "]]&gt;")?
                }
                Some(c) => self.character(c)?,
            }
        }
        if self.pos > start {
            self.builder.token(TEXT.into(), &self.src[start..self.pos]);
        }
        Ok(())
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
