//! **Syntax colors**: which part of a text is a tag, a name, a value and so
//! on. The hosts say which color each kind has.
//!
//! For the **Raw pane** this reads one line at a time, also in a text that
//! does not parse: what is open at the start of a line, its [`Open`], is all
//! it has to know of the lines before. So a change costs only the lines up to
//! the first that starts as before. The parsers decide what the tree is; here
//! some rare cases are only near to that.

use crate::syntax::SourceFormat;
use std::ops::Range;

/// What comes after so many bytes of a row or a line has no color.
const LONGEST: usize = 10_000;

/// A part of a text, in bytes, with the color of `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Colored {
    pub start: usize,
    pub end: usize,
    pub kind: ColorKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ColorKind {
    Tag,
    Name,
    Value,
    /// `<`, `=` and the like.
    Mark,
    Comment,
    Declaration,
    /// The text of a heading in Markdown.
    Heading,
}

/// Joins it to the last one when that has the same kind and ends there.
fn add(colors: &mut Vec<Colored>, range: Range<usize>, kind: ColorKind) {
    match colors.last_mut() {
        _ if range.is_empty() => {}
        Some(last) if last.kind == kind && last.end == range.start => last.end = range.end,
        _ => colors.push(Colored {
            start: range.start,
            end: range.end,
            kind,
        }),
    }
}

/// The colors of a text made of `parts`, one after another.
pub(crate) fn of_parts<'a>(
    parts: impl IntoIterator<Item = (&'a str, Option<ColorKind>)>,
) -> Vec<Colored> {
    let mut colors = Vec::new();
    let mut start = 0;
    for (part, kind) in parts {
        if start >= LONGEST {
            break;
        }
        let end = start + part.len();
        if let Some(kind) = kind {
            add(&mut colors, start..end, kind);
        }
        start = end;
    }
    colors
}

/// What a line begins inside of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Open {
    #[default]
    Text,
    Comment,
    Cdata,
    /// `<? … ?>`
    Instruction,
    /// `<!DOCTYPE … >`; `subset`: between its `[` and `]`.
    Doctype {
        subset: bool,
        inside: Inside,
    },
    /// A tag, after its name.
    Tag {
        then: Verbatim,
        inside: Attribute,
    },
    /// Text in which only the end tag counts.
    Verbatim(Verbatim),
    Markdown(Markdown),
}

/// Where a `>` or `]` does not end a DOCTYPE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Inside {
    #[default]
    Nothing,
    Quote(u8),
    Comment,
    Instruction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Attribute {
    Name,
    /// After the `=`.
    Value,
    Quote(u8),
}

/// The Element of HTML that is open: an index into `VERBATIM`, or none.
type Verbatim = Option<u8>;

/// Elements of HTML that have no tags inside.
const VERBATIM: [&str; 8] = [
    "iframe", "noembed", "noframes", "script", "style", "textarea", "title", "xmp",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Markdown {
    /// How far the text of the list item around it is moved in, or 0.
    indent: u8,
    block: Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    None,
    Comment,
    /// Its closing line is there; `+` or `-`.
    FrontMatter(u8),
    Fence {
        letter: u8,
        length: u8,
        quotes: u8,
    },
}

/// Where the colors of a line go, if they are `wanted`.
#[derive(Default)]
struct Out {
    wanted: bool,
    colors: Vec<Colored>,
}

impl Out {
    fn put(&mut self, range: Range<usize>, kind: ColorKind) {
        if self.wanted {
            add(&mut self.colors, range, kind);
        }
    }
}

/// What the first line of `text` begins inside of.
pub(crate) fn at_start(text: &str, format: SourceFormat) -> Open {
    if format != SourceFormat::Markdown {
        return Open::Text;
    }
    let mut lines = text.lines().map(str::trim_end);
    let mark = lines.next().filter(|line| matches!(*line, "---" | "+++"));
    let block = match mark.filter(|mark| lines.any(|line| line == *mark)) {
        Some(mark) => Block::FrontMatter(mark.as_bytes()[0]),
        None => Block::None,
    };
    Open::Markdown(Markdown { indent: 0, block })
}

/// What the line after `line` begins inside of. `first`: `line` is the first.
pub(crate) fn after(line: &str, open: Open, first: bool, format: SourceFormat) -> Open {
    read(line, open, first, format, &mut Out::default())
}

/// The colors of `line`, which begins inside of `open`.
pub(crate) fn of_line(line: &str, open: Open, first: bool, format: SourceFormat) -> Vec<Colored> {
    let mut end = line.len().min(LONGEST);
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = Out {
        wanted: true,
        ..Out::default()
    };
    read(&line[..end], open, first, format, &mut out);
    out.colors
}

fn read(line: &str, open: Open, first: bool, format: SourceFormat, out: &mut Out) -> Open {
    match open {
        Open::Markdown(open) => Open::Markdown(markdown(line, open, first, out)),
        _ => markup(line, open, format == SourceFormat::Html, out),
    }
}

/// Where `part` ends in `line`, looked for from `at` on.
fn end_of(line: &str, at: usize, part: &str) -> Option<usize> {
    let (first, rest) = part.as_bytes().split_first()?;
    let bytes = line.as_bytes();
    let mut from = at;
    loop {
        from += bytes[from..].iter().position(|byte| byte == first)? + 1;
        if bytes[from..].starts_with(rest) {
            return Some(from + rest.len());
        }
    }
}

fn is_blank(byte: u8) -> bool {
    byte.is_ascii_whitespace()
}

/// XML and HTML.
fn markup(line: &str, mut open: Open, html: bool, out: &mut Out) -> Open {
    use ColorKind::{Comment, Declaration, Mark, Name, Tag, Value};
    let bytes = line.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let start = at;
        // To the end of `part`, or of the line.
        let to = |part: &str, open: Open| match end_of(line, start, part) {
            Some(end) => (end, Open::Text),
            None => (bytes.len(), open),
        };
        match open {
            Open::Text => {
                let Some(next) = rest.iter().position(|&byte| byte == b'<') else {
                    return open;
                };
                at += next;
                let rest = &bytes[at..];
                let begin = |mark: &[u8]| {
                    let written = rest.get(..mark.len());
                    written.is_some_and(|written| written.eq_ignore_ascii_case(mark))
                };
                if rest.starts_with(b"<!--") {
                    // In HTML `<!-->` is a whole comment.
                    let whole = [&b"<!-->"[..], b"<!--->"].into_iter().find(|w| begin(w));
                    let length = whole.filter(|_| html).map_or(4, <[u8]>::len);
                    out.put(at..at + length, Comment);
                    open = if length > 4 { open } else { Open::Comment };
                    at += length;
                } else if rest.starts_with(b"<![CDATA[") {
                    out.put(at..at + 9, Declaration);
                    open = Open::Cdata;
                    at += 9;
                } else if rest.starts_with(b"<?") {
                    out.put(at..at + 2, Declaration);
                    open = Open::Instruction;
                    at += 2;
                } else if begin(b"<!DOCTYPE") {
                    out.put(at..at + 9, Declaration);
                    let inside = Inside::Nothing;
                    open = Open::Doctype {
                        subset: false,
                        inside,
                    };
                    at += 9;
                } else {
                    let slash = usize::from(rest.get(1) == Some(&b'/'));
                    let name = at + 1 + slash;
                    let is_end = |byte: &u8| is_blank(*byte) || b"<>/=\"'".contains(byte);
                    let length = bytes[name..].iter().position(is_end);
                    let end = length.map_or(bytes.len(), |length| name + length);
                    let is_first = |byte: &u8| {
                        byte.is_ascii_alphabetic() || b"_:".contains(byte) || !byte.is_ascii()
                    };
                    if !bytes[name..end].first().is_some_and(is_first) {
                        at += 1;
                        continue;
                    }
                    out.put(at..name, Mark);
                    out.put(name..end, Tag);
                    let is = |verbatim: &&str| verbatim.eq_ignore_ascii_case(&line[name..end]);
                    let then = match html && slash == 0 {
                        true => VERBATIM.iter().position(is).map(|index| index as u8),
                        false => None,
                    };
                    open = Open::Tag {
                        then,
                        inside: Attribute::Name,
                    };
                    at = end;
                }
            }
            Open::Comment => {
                (at, open) = to("-->", open);
                if html {
                    if let Some(end) = end_of(&line[..at], start, "--!>") {
                        (at, open) = (end, Open::Text);
                    }
                }
                out.put(start..at, Comment);
            }
            Open::Cdata => {
                (at, open) = to("]]>", open);
                if open == Open::Text {
                    out.put(at - 3..at, Declaration);
                }
            }
            Open::Instruction => {
                (at, open) = to(if html { ">" } else { "?>" }, open);
                out.put(start..at, Declaration);
            }
            Open::Doctype { subset, inside } => {
                let mut kind = Declaration;
                let (end, closed) = match inside {
                    Inside::Nothing => {
                        let is_end = |byte: &u8| b"[]<>\"'".contains(byte);
                        let Some(next) = rest.iter().position(is_end) else {
                            out.put(start..bytes.len(), Declaration);
                            return open;
                        };
                        at += next;
                        let rest = &bytes[at..];
                        let doctype = |subset, inside| Open::Doctype { subset, inside };
                        let (length, next) = match rest[0] {
                            b'[' => (1, doctype(!html, Inside::Nothing)),
                            b']' => (1, doctype(false, Inside::Nothing)),
                            b'>' if !subset => (1, Open::Text),
                            quote @ (b'"' | b'\'') if !html => {
                                (1, doctype(subset, Inside::Quote(quote)))
                            }
                            _ if subset && rest.starts_with(b"<!--") => {
                                out.put(start..at, Declaration);
                                out.put(at..at + 4, Comment);
                                at += 4;
                                open = doctype(subset, Inside::Comment);
                                continue;
                            }
                            _ if subset && rest.starts_with(b"<?") => {
                                (2, doctype(subset, Inside::Instruction))
                            }
                            _ => (1, open),
                        };
                        open = next;
                        at += length;
                        out.put(start..at, Declaration);
                        continue;
                    }
                    Inside::Quote(b'"') => to("\"", open),
                    Inside::Quote(_) => to("'", open),
                    Inside::Instruction => to("?>", open),
                    Inside::Comment => {
                        kind = Comment;
                        to("-->", open)
                    }
                };
                at = end;
                if closed == Open::Text {
                    let inside = Inside::Nothing;
                    open = Open::Doctype { subset, inside };
                }
                out.put(start..at, kind);
            }
            Open::Tag {
                then,
                inside: Attribute::Quote(quote),
            } => {
                let end = rest.iter().position(|&byte| byte == quote);
                at = end.map_or(bytes.len(), |end| at + end + 1);
                out.put(start..at, Value);
                if end.is_some() {
                    open = Open::Tag {
                        then,
                        inside: Attribute::Name,
                    };
                }
            }
            Open::Tag { then, inside } => match rest[0] {
                byte if is_blank(byte) => at += 1,
                b'>' => {
                    out.put(at..at + 1, Mark);
                    open = then.map_or(Open::Text, |_| Open::Verbatim(then));
                    at += 1;
                }
                // A new tag begins before this one ends, while it is typed.
                b'<' => open = Open::Text,
                b'/' if inside == Attribute::Name => {
                    out.put(at..at + 1, Mark);
                    // In SVG `<title/>` ends itself. In HTML its end tag
                    // comes next as a rule, so the difference is small.
                    let ends = rest.get(1) == Some(&b'>');
                    let then = then.filter(|_| !ends);
                    open = Open::Tag { then, inside };
                    at += 1;
                }
                b'=' if inside == Attribute::Name => {
                    out.put(at..at + 1, Mark);
                    open = Open::Tag {
                        then,
                        inside: Attribute::Value,
                    };
                    at += 1;
                }
                quote @ (b'"' | b'\'') if inside == Attribute::Value => {
                    out.put(at..at + 1, Value);
                    open = Open::Tag {
                        then,
                        inside: Attribute::Quote(quote),
                    };
                    at += 1;
                }
                _ => {
                    let is_name = inside == Attribute::Name;
                    let is_end = |byte: &u8| {
                        is_blank(*byte) || b"<>".contains(byte) || is_name && b"/=".contains(byte)
                    };
                    let length = rest.iter().position(is_end).unwrap_or(rest.len());
                    out.put(at..at + length, if is_name { Name } else { Value });
                    open = Open::Tag {
                        then,
                        inside: Attribute::Name,
                    };
                    at += length;
                }
            },
            Open::Verbatim(name) => {
                let name = VERBATIM[usize::from(name.unwrap_or_default())];
                let Some(end) = end_of(line, at, "</") else {
                    return open;
                };
                at = end;
                let written = bytes.get(at..at + name.len());
                let after = bytes.get(at + name.len());
                if written.is_some_and(|written| written.eq_ignore_ascii_case(name.as_bytes()))
                    && after.is_none_or(|&byte| is_blank(byte) || b"/>".contains(&byte))
                {
                    at -= 2;
                    open = Open::Text;
                }
            }
            Open::Markdown(_) => return open,
        }
    }
    open
}

/// One line of Markdown.
fn markdown(line: &str, mut open: Markdown, first: bool, out: &mut Out) -> Markdown {
    use ColorKind::{Comment, Declaration, Heading, Mark, Name, Value};
    let bytes = line.as_bytes();
    match open.block {
        Block::FrontMatter(letter) => {
            out.put(0..line.len(), Declaration);
            if !first && line.trim_end().as_bytes() == [letter; 3] {
                open.block = Block::None;
            }
            return open;
        }
        Block::Comment => {
            let end = end_of(line, 0, "-->");
            out.put(0..end.unwrap_or(line.len()), Comment);
            if let Some(end) = end {
                open.block = Block::None;
                inline(line, end, None, out);
            }
            return open;
        }
        _ => {}
    }
    let begins_text = bytes.first().is_some_and(u8::is_ascii_alphabetic);
    if begins_text && open.block == Block::None && !out.wanted {
        open.indent = 0;
        return open;
    }
    let blank = |from: usize| bytes[from..].iter().take_while(|b| is_blank(**b)).count();
    let run = |from: usize, letter: u8| bytes[from..].iter().take_while(|b| **b == letter).count();
    // The quotes and list items that the line is in.
    let (mut at, mut quotes, mut from) = (0, 0u8, 0);
    let mut spaces = blank(0);
    while bytes.get(at + spaces) == Some(&b'>') && spaces <= usize::from(open.indent) + 3 {
        if let Block::Fence { quotes: most, .. } = open.block {
            if quotes == most {
                break;
            }
        }
        out.put(at + spaces..at + spaces + 1, Mark);
        at += spaces + 1;
        quotes += 1;
        from = at;
        spaces = blank(at);
    }
    if at + spaces == bytes.len() && (quotes > 0 || !matches!(open.block, Block::Fence { .. })) {
        return open;
    }
    if let Block::Fence {
        letter,
        length,
        quotes: around,
    } = open.block
    {
        let is_blank_line = at + spaces == bytes.len();
        // It ends where the quote or the list item around it ends.
        if quotes >= around && (is_blank_line || spaces >= usize::from(open.indent).min(1)) {
            let start = at + spaces;
            let marks = run(start, letter);
            let closes = marks >= usize::from(length)
                && spaces <= usize::from(open.indent) + 3
                && start + marks + blank(start + marks) == bytes.len();
            if closes {
                out.put(start..start + marks, Mark);
                open.block = Block::None;
            } else {
                out.put(at..bytes.len(), Value);
            }
            return open;
        }
        open.block = Block::None;
        if is_blank_line {
            return open;
        }
    }
    if spaces == 0 && quotes == 0 {
        open.indent = 0;
    }
    if spaces > usize::from(open.indent) + 3 {
        // Code, as it is moved in.
        return open;
    }
    at += spaces;
    // `* * *` and `---`
    let letter = bytes[at];
    let is_rule = b"*-_".contains(&letter)
        && bytes[at..].iter().all(|b| *b == letter || is_blank(*b))
        && bytes[at..].iter().filter(|b| **b == letter).count() >= 3;
    if is_rule {
        out.put(at..bytes.len(), Mark);
        return open;
    }
    while let Some(length) = list_mark(&bytes[at..]) {
        out.put(at..at + length, Mark);
        at += length;
        let spaces = blank(at);
        // More are code inside the item.
        at += if spaces > 4 { 1 } else { spaces };
        open.indent = u8::try_from(at - from).unwrap_or(u8::MAX);
        let is_task = bytes[at..].starts_with(b"[") && bytes.get(at + 2) == Some(&b']');
        if is_task
            && b" xX".contains(&bytes[at + 1])
            && bytes.get(at + 3).is_none_or(|b| is_blank(*b))
        {
            out.put(at..at + 3, Mark);
            at += 3;
        }
    }
    let Some(&letter) = bytes.get(at) else {
        return open;
    };
    match letter {
        b'`' | b'~' => {
            let length = run(at, letter);
            let info = at + length;
            if length >= 3 && !(letter == b'`' && bytes[info..].contains(&b'`')) {
                out.put(at..info, Mark);
                let start = info + blank(info);
                let word = bytes[start..].iter().position(|b| is_blank(*b));
                out.put(start..word.map_or(bytes.len(), |word| start + word), Name);
                let length = u8::try_from(length).unwrap_or(u8::MAX);
                open.block = Block::Fence {
                    letter,
                    length,
                    quotes,
                };
                return open;
            }
        }
        b'#' => {
            let level = run(at, b'#');
            let text = at + level;
            if level <= 6 && bytes.get(text).is_none_or(|b| is_blank(*b)) {
                out.put(at..text, Mark);
                inline(line, text + blank(text), Some(Heading), out);
                return open;
            }
        }
        b'<' if bytes[at..].starts_with(b"<!--") && end_of(line, at, "-->").is_none() => {
            out.put(at..bytes.len(), Comment);
            open.block = Block::Comment;
            return open;
        }
        b'[' => {
            // `[name]: address`
            let end = bytes[at..]
                .iter()
                .position(|b| *b == b']')
                .map(|end| at + end);
            if let Some(end) = end.filter(|end| bytes.get(end + 1) == Some(&b':')) {
                out.put(at..at + 1, Mark);
                out.put(end..end + 2, Mark);
                let address = end + 2 + blank(end + 2);
                if bytes[at + 1] == b'^' {
                    inline(line, address, None, out);
                } else {
                    out.put(address..line.trim_end().len().max(address), Value);
                }
                return open;
            }
        }
        _ => {}
    }
    inline(line, at, None, out);
    open
}

/// How long the mark of a list item is, if `line` begins with one.
fn list_mark(line: &[u8]) -> Option<usize> {
    let digits = line.iter().take_while(|b| b.is_ascii_digit()).count();
    let is_mark = match digits {
        0 => b"-*+".contains(line.first()?),
        _ => digits <= 9 && b".)".contains(line.get(digits)?),
    };
    let ends = line.get(digits + 1).is_none_or(|b| is_blank(*b));
    (is_mark && ends).then_some(digits + 1)
}

/// The text of a paragraph or heading from `at` on; `rest` is the kind of what
/// has no other.
fn inline(line: &str, mut at: usize, rest: Option<ColorKind>, out: &mut Out) {
    use ColorKind::{Comment, Mark, Value};
    // Nothing here goes on in the next line.
    if !out.wanted {
        return;
    }
    let bytes = line.as_bytes();
    let run = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| **b == bytes[from])
            .count()
    };
    let mut found: Vec<(Range<usize>, ColorKind)> = Vec::new();
    let start = at;
    // `*` and `_` that may begin an emphasis, and the `[` of a link.
    let mut begun: Vec<Range<usize>> = Vec::new();
    let mut brackets: Vec<usize> = Vec::new();
    // No run of so many backticks comes after this place.
    let mut no_ticks = [usize::MAX; 32];
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if bytes.get(at + 1).is_some_and(u8::is_ascii_punctuation) => at += 2,
            b'`' => {
                let length = run(at);
                let known = no_ticks.get_mut(length);
                let mut end = None;
                if known.as_ref().is_none_or(|known| **known == usize::MAX) {
                    let mut from = at + length;
                    while let Some(next) = bytes[from..].iter().position(|b| *b == b'`') {
                        let ticks = run(from + next);
                        from += next + ticks;
                        if ticks == length {
                            end = Some(from);
                            break;
                        }
                    }
                    if let (None, Some(known)) = (end, known) {
                        *known = at;
                    }
                }
                if let Some(end) = end {
                    found.push((at..end, Value));
                }
                at = end.unwrap_or(at + length);
            }
            letter @ (b'*' | b'_') => {
                let end = at + run(at);
                let before = line[start..at].chars().next_back();
                let after = line[end..].chars().next();
                let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
                let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
                let begins = !space(after) && (letter == b'*' || !word(before));
                let ends = !space(before) && (letter == b'*' || !word(after));
                let same =
                    |mark: &Range<usize>| mark.len() == end - at && bytes[mark.start] == letter;
                match begun.iter().rposition(same).filter(|_| ends) {
                    Some(index) => {
                        found.push((begun[index].clone(), Mark));
                        found.push((at..end, Mark));
                        begun.truncate(index);
                    }
                    None if begins => begun.push(at..end),
                    None => {}
                }
                at = end;
            }
            b'[' => {
                brackets.push(at);
                at += 1;
            }
            b']' => {
                let begin = brackets.pop();
                at += 1;
                let close = match bytes.get(at) {
                    Some(b'(') => b')',
                    Some(b'[') => b']',
                    _ => continue,
                };
                let end = link_end(&bytes[at + 1..], close).map(|end| at + 1 + end);
                let (Some(begin), Some(end)) = (begin, end) else {
                    continue;
                };
                let image = begin > start && bytes[begin - 1] == b'!';
                found.push((begin - usize::from(image)..begin + 1, Mark));
                found.push((at - 1..at + 1, Mark));
                found.push((at + 1..end, Value));
                found.push((end..end + 1, Mark));
                at = end + 1;
            }
            b'<' if bytes[at..].starts_with(b"<!--") => {
                let end = end_of(line, at, "-->");
                if let Some(end) = end {
                    found.push((at..end, Comment));
                }
                at = end.unwrap_or(at + 4);
            }
            b'<' => {
                let is_end = |b: &u8| is_blank(*b) || b"<>".contains(b);
                let end = bytes[at + 1..]
                    .iter()
                    .position(is_end)
                    .map(|end| at + 1 + end);
                let address = end.filter(|end| bytes[*end] == b'>').map(|end| at + 1..end);
                match address.filter(|a| bytes[a.clone()].iter().any(|b| b":@".contains(b))) {
                    Some(address) => {
                        found.push((at..at + 1, Mark));
                        found.push((address.clone(), Value));
                        found.push((address.end..address.end + 1, Mark));
                        at = address.end + 1;
                    }
                    None => at += 1,
                }
            }
            _ => at += 1,
        }
    }
    found.sort_by_key(|(range, _)| range.start);
    let mut done = start;
    for (range, kind) in found {
        if let Some(rest) = rest {
            out.put(done..range.start, rest);
        }
        done = range.end;
        out.put(range, kind);
    }
    if let Some(rest) = rest {
        out.put(done..line.len(), rest);
    }
}

/// Where the `)` or `]` is that ends the address of a link.
fn link_end(line: &[u8], close: u8) -> Option<usize> {
    let mut depth = 0;
    let mut escaped = false;
    for (at, &byte) in line.iter().enumerate() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            _ if byte == close && depth == 0 => return Some(at),
            b')' if close == b')' => depth -= 1,
            b'(' if close == b')' => depth += 1,
            _ => {}
        }
    }
    None
}
