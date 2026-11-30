//! Small text-scanning helpers shared by the macro-expansion pass
//! (`expand.rs`) and the structural declaration parser (`parse.rs`).

/// Index one past the top-level `>` that ends a markup declaration whose
/// keyword ends at `start` (e.g. right after `<!ELEMENT`), respecting
/// single/double-quoted literals so a `>` inside a default value does not
/// end the declaration early.
pub fn find_decl_end(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
                i += 1;
            }
            None => {
                if b == b'\'' || b == b'"' {
                    quote = Some(b);
                    i += 1;
                } else if b == b'>' {
                    return i + 1;
                } else {
                    i += 1;
                }
            }
        }
    }
    bytes.len()
}

/// A cursor for the small grammars inside an expanded declaration body
/// (content models, ATTLIST attribute defs, NOTATION ids).
pub struct Cursor<'a> {
    pub s: &'a str,
    pub pos: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(s: &'a str) -> Self {
        Cursor { s, pos: 0 }
    }

    pub fn peek(&self) -> Option<char> {
        self.s[self.pos..].chars().next()
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.s.len()
    }

    pub fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }

    pub fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    /// Consumes `kw` if it occurs here as a whole token (not a prefix of a
    /// longer identifier), e.g. `IDREFS` does not falsely match `ID`.
    pub fn try_consume_keyword(&mut self, kw: &str) -> bool {
        if self.s[self.pos..].starts_with(kw) {
            let after = self.pos + kw.len();
            let boundary = self.s[after..]
                .chars()
                .next()
                .map(|c| !c.is_alphanumeric())
                .unwrap_or(true);
            if boundary {
                self.pos = after;
                return true;
            }
        }
        false
    }

    /// An XML Name or Nmtoken (this spike does not need to tell them apart).
    pub fn parse_name(&mut self) -> String {
        self.skip_ws();
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_alphanumeric() || "._-:".contains(c)) {
            self.pos += self.peek().unwrap().len_utf8();
        }
        self.s[start..self.pos].to_string()
    }

    /// A single/double-quoted literal; returns its content with the quotes
    /// consumed. Empty string (cursor unmoved) if there is no literal here.
    pub fn parse_literal(&mut self) -> String {
        self.skip_ws();
        let q = match self.peek() {
            Some(c @ ('"' | '\'')) => c,
            _ => return String::new(),
        };
        self.pos += 1;
        let start = self.pos;
        match self.s[self.pos..].find(q) {
            Some(end) => {
                let content = self.s[start..start + end].to_string();
                self.pos = start + end + 1;
                content
            }
            None => {
                let content = self.s[start..].to_string();
                self.pos = self.s.len();
                content
            }
        }
    }
}

pub fn is_name_token(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-:".contains(c))
}

pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
