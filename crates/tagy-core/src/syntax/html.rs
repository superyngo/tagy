//! Lossless HTML parser over a rowan CST.
//!
//! `html5gum` says where each tag, comment and declaration is; what lies
//! between two of them is text. The tree has the tags as written: nothing is
//! added or moved, but left-out end tags follow the rules of HTML
//! (`docs/plan/2026-12-25-html-plan.md`, Behavior). Every text parses.

use super::{SyntaxKind, SyntaxKind::*, SyntaxNode};
use html5gum::emitters::callback::{Callback, CallbackEmitter, CallbackEvent};
use html5gum::{Emitter, ForwardingEmitter, Span, State, StringReader, Tokenizer};
use rowan::{GreenNode, GreenNodeBuilder};
use std::borrow::Cow;
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

/// How many Elements can be inside each other. A deeper one stands beside
/// the last instead, as in browsers: the walks over the tree call themselves
/// for each level.
const MAX_DEPTH: usize = super::xml::MAX_DEPTH;

pub fn parse(src: &str) -> GreenNode {
    let mut p = Parser::new(src, Vec::new());
    p.run(None);
    p.finish()
}

/// Where a part of a document stands.
pub struct Place<'a> {
    /// The tags of the Elements around it, from the outermost.
    pub around: Vec<&'a str>,
    /// Those of the Elements open right before it, inside `around`: a sibling
    /// without its end tag, and what is so at its end.
    pub open_before: Vec<&'a str>,
    /// Whether the last thing in those is a text.
    pub follows_text: bool,
    /// The same right after it, as the document is.
    pub open_after: Vec<&'a str>,
    /// The document after it.
    pub after: &'a str,
}

/// Parses `src`, which takes the place of a part of a document. `None` when
/// what is around that part would then not be read as before.
pub fn parse_at(src: &str, place: &Place) -> Option<GreenNode> {
    let depth = place.around.len();
    let open = opened(place.around.iter().chain(&place.open_before));
    // Something that is not what it seems without what follows, as `</`,
    // takes in this too.
    let end = match open.last().filter(|o| text_state(o).is_some()) {
        _ if place.after.is_empty() => None,
        Some(o) => Some(format!("</{}>", o.name)),
        None => Some("<!---->".to_string()),
    };
    let source = format!("{src}{}", end.as_deref().unwrap_or_default());
    let mut p = Parser::new(&source, open);
    p.floor = depth;
    p.follows_text = place.follows_text;
    if !p.run(end.map(|_| src.len())) || p.is_broken || p.lowest < depth {
        return None;
    }
    // A text can come after an open `<head>`, and end it.
    let is_text = |after: &str| {
        !after.is_empty() && !after.starts_with(CDATA_START) && first_mark(after, &p.open).is_none()
    };
    if p.ends_in_text && is_text(place.after) {
        return None;
    }
    let before = opened(place.around.iter().chain(&place.open_after));
    let is_same = place.after.is_empty()
        || after_next(place.after, p.open.clone()) == after_next(place.after, before);
    is_same.then(|| p.finish())
}

/// Parses the tags of one Element that has the tag `tag`, without what is
/// between them. `None` when they are not its tags.
pub fn parse_tags(open: &str, close: &str, tag: &str, around: &[&str]) -> Option<GreenNode> {
    let source = format!("{open}{close}");
    let mark = first_mark(&source, &[])?;
    let is_same = mark.kind == MarkKind::StartTag
        && mark.range == (0..open.len())
        && tag_name(&source[1..]).eq_ignore_ascii_case(tag);
    if !is_same {
        return None;
    }
    let mut p = Parser::new(&source, opened(around));
    p.run(None);
    Some(p.finish())
}

/// Whether `text` is one comment and no more.
pub fn is_comment(text: &str) -> bool {
    text.starts_with("<!--")
        && first_mark(text, &[])
            .is_some_and(|mark| mark.kind == MarkKind::Comment && mark.range == (0..text.len()))
}

/// Whether `text` ends in what could be the start of some markup.
pub fn is_cut_off(text: &str) -> bool {
    let source = format!("{text}<!---->");
    let mark = tokenizer(&source, None, Rc::default()).next();
    !matches!(mark, Some(Ok(mark)) if mark.range.start == text.len())
}

/// The end tags in `gap`, which has nothing else but white space.
pub fn end_tags(gap: &str) -> Vec<String> {
    let marks = tokenizer(gap, None, Rc::default()).filter_map(Result::ok);
    let names = marks.map(|mark| tag_name(&gap[mark.range][2..]));
    names.map(|name| format!("</{name}>")).collect()
}

/// The ID that `target`, the part of a link after its `#`, means.
pub fn fragment(target: &str) -> Cow<'_, str> {
    if !target.contains(['%', '&']) {
        return Cow::Borrowed(target);
    }
    let target = target.replace("&amp;", "&");
    let mut bytes = Vec::with_capacity(target.len());
    let mut rest = target.as_bytes();
    while let [first, after @ ..] = rest {
        let hex = |byte: u8| (byte as char).to_digit(16);
        let code = match (first, after) {
            (b'%', [a, b, ..]) => hex(*a).zip(hex(*b)),
            _ => None,
        };
        bytes.push(code.map_or(*first, |(a, b)| (a * 16 + b) as u8));
        rest = &after[if code.is_some() { 2 } else { 0 }..];
    }
    Cow::Owned(String::from_utf8(bytes).unwrap_or(target))
}

/// The first end tag in `src` that closes nothing there.
pub fn stray_end_tag(src: &str) -> Option<String> {
    let root = SyntaxNode::new_root(parse(src));
    let mut tokens = root.children_with_tokens();
    let stray = tokens.find(|child| child.kind() == STRAY_END_TAG);
    stray.map(|tag| tag.to_string())
}

/// Whether `name` can be written as the name of an **Attribute**, or of a tag
/// when it starts with a letter.
pub fn is_name(name: &str) -> bool {
    !name.contains(|c: char| c.is_control() || " \"'<=>/".contains(c))
}

/// Whether what is inside this tag is one text, whatever it looks like.
pub fn is_text_only(name: &str) -> bool {
    let name = lower(name);
    text_state(&Open::new(name, None)).is_some()
}

/// Which of `open` are still so when the markup right at the start of `after`
/// has ended those it ends.
fn after_next(after: &str, open: Vec<Open>) -> Vec<String> {
    let mark = first_mark(after, &open);
    let mut p = Parser::new(after, open);
    if let Some(mark) = mark {
        p.close_by(&mark);
    }
    p.open.iter().map(|open| open.name.to_string()).collect()
}

/// The Elements with these `tags`, each inside the one before.
fn opened<'a: 'b, 'b>(tags: impl IntoIterator<Item = &'b &'a str>) -> Vec<Open<'a>> {
    let mut open: Vec<Open> = Vec::new();
    for tag in tags {
        let next = Open::new(lower(tag), open.last());
        open.push(next);
    }
    open
}

fn first_mark(src: &str, open: &[Open]) -> Option<Mark> {
    let mark = tokenizer(src, open.last(), Rc::default()).next();
    mark.and_then(Result::ok)
        .filter(|mark| mark.range.start == 0)
}

fn tokenizer<'a>(
    src: &'a str,
    inside: Option<&Open>,
    around: Rc<Around>,
) -> Tokenizer<StringReader<'a>, Marks> {
    around.foreign.set(inside.is_some_and(|open| open.foreign));
    let mut inner = CallbackEmitter::new(Marker(0));
    let state = inside.and_then(text_state);
    if let (Some(open), Some(_)) = (inside, state) {
        inner.set_last_start_tag(Some(open.name.as_bytes()));
    }
    let mut tokenizer = Tokenizer::new_with_emitter(src, Marks { inner, around });
    if let Some(state) = state {
        tokenizer.set_state(state);
    }
    tokenizer
}

const CDATA_START: &str = "<![CDATA[";

const VOID: &[&str] = &[
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input",
    "keygen", "link", "meta", "param", "source", "track", "wbr",
];

/// Whether `name` is an Element that has no content and no end tag.
pub fn is_void(name: &str) -> bool {
    VOID.contains(&name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarkKind {
    StartTag,
    EndTag,
    Comment,
    Doctype,
    Instruction,
}

/// One piece of markup and where it is.
struct Mark {
    kind: MarkKind,
    range: Range<usize>,
}

/// Makes a [`Mark`] of each piece of markup, and knows where the start tag
/// it is in starts.
struct Marker(usize);

impl Callback<Mark, usize> for Marker {
    fn handle_event(&mut self, event: CallbackEvent<'_>, span: Span<usize>) -> Option<Mark> {
        let mut start = span.start;
        let kind = match event {
            CallbackEvent::OpenStartTag { .. } => {
                self.0 = start;
                return None;
            }
            CallbackEvent::CloseStartTag { .. } => {
                start = self.0;
                MarkKind::StartTag
            }
            CallbackEvent::EndTag { .. } => MarkKind::EndTag,
            CallbackEvent::Comment { .. } => MarkKind::Comment,
            CallbackEvent::Doctype { .. } => MarkKind::Doctype,
            CallbackEvent::ProcessingInstruction { .. } => MarkKind::Instruction,
            _ => return None,
        };
        let range = start..span.end;
        Some(Mark { kind, range })
    }
}

/// What the tokenizer and the parser tell each other.
#[derive(Default)]
struct Around {
    /// Whether what comes is right inside an SVG or MathML Element.
    foreign: Cell<bool>,
    /// How many CDATA sections there were since the last [`Mark`].
    sections: Cell<usize>,
}

/// Only SVG and MathML have CDATA sections, so the tokenizer has to know
/// when it is in one.
struct Marks {
    inner: CallbackEmitter<Marker, Mark, usize>,
    around: Rc<Around>,
}

impl ForwardingEmitter for Marks {
    type Token = Mark;
    fn inner(&mut self) -> &mut impl Emitter<Token = Mark> {
        &mut self.inner
    }
    fn adjusted_current_node_present_but_not_in_html_namespace(&mut self) -> bool {
        let foreign = self.around.foreign.get();
        let sections = &self.around.sections;
        sections.set(sections.get() + usize::from(foreign));
        foreign
    }
}

/// SVG and MathML Elements with HTML in them.
const HTML_INSIDE: &[&str] = &[
    "annotation-xml",
    "desc",
    "foreignobject",
    "mi",
    "mn",
    "mo",
    "ms",
    "mtext",
    "title",
];

/// Whether this SVG or MathML Element, in lower case, has HTML in it.
pub fn has_html_inside(name: &str) -> bool {
    HTML_INSIDE.contains(&name)
}

/// An Element whose end is not reached.
#[derive(Clone)]
struct Open<'a> {
    /// In lower case.
    name: Cow<'a, str>,
    /// Whether the tags directly inside it are of SVG or MathML.
    foreign: bool,
    /// Whether it is itself of SVG or MathML.
    is_foreign: bool,
}

impl<'a> Open<'a> {
    /// `name` in lower case.
    fn new(name: Cow<'a, str>, parent: Option<&Open>) -> Self {
        let is_foreign = parent.is_some_and(|o| o.foreign) || matches!(&*name, "svg" | "math");
        // Inside these the page goes on.
        let is_html_inside = has_html_inside(&name);
        Self {
            foreign: is_foreign && !is_html_inside,
            is_foreign,
            name,
        }
    }

    /// Ends the search for an open Element that a tag could close.
    fn is_scope(&self) -> bool {
        match self.is_foreign {
            true => !self.foreign,
            false => matches!(
                &*self.name,
                "applet"
                    | "caption"
                    | "html"
                    | "table"
                    | "td"
                    | "th"
                    | "marquee"
                    | "object"
                    | "template"
            ),
        }
    }
}

const CLOSES_P: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "center",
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
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "li",
    "listing",
    "main",
    "menu",
    "nav",
    "ol",
    "p",
    "plaintext",
    "pre",
    "search",
    "section",
    "summary",
    "table",
    "ul",
    "xmp",
];

/// Start tags that close an open `<p>`.
fn closes_p(name: &str) -> bool {
    CLOSES_P.contains(&name)
}

const SPECIAL: &[&str] = &[
    "applet", "body", "button", "caption", "colgroup", "frameset", "head", "html", "iframe",
    "marquee", "noembed", "noframes", "noscript", "object", "script", "select", "style", "tbody",
    "td", "template", "textarea", "tfoot", "th", "thead", "title", "tr",
];

/// The Elements HTML calls special: an end tag of another kind does not
/// reach past them.
fn is_special(name: &str) -> bool {
    closes_p(name) || is_void(name) || SPECIAL.contains(&name)
}

fn is_heading(name: &str) -> bool {
    matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

fn is_table_part(name: &str) -> bool {
    matches!(name, "caption" | "colgroup" | "tbody" | "tfoot" | "thead")
}

const IN_HEAD: &[&str] = &[
    "base", "basefont", "bgsound", "head", "link", "meta", "noframes", "noscript", "script",
    "style", "template", "title",
];

/// What can stand in `<head>`; anything else closes it.
fn stands_in_head(name: &str) -> bool {
    IN_HEAD.contains(&name)
}

const ENDS_FOREIGN: &[&str] = &[
    "b",
    "big",
    "blockquote",
    "body",
    "br",
    "center",
    "code",
    "dd",
    "div",
    "dl",
    "dt",
    "em",
    "embed",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "hr",
    "i",
    "img",
    "li",
    "listing",
    "menu",
    "meta",
    "nobr",
    "ol",
    "p",
    "pre",
    "ruby",
    "s",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "sup",
    "table",
    "tt",
    "u",
    "ul",
    "var",
];

/// HTML tags that end an SVG or MathML they stand in.
fn ends_foreign(name: &str) -> bool {
    ENDS_FOREIGN.contains(&name)
}

/// How the text inside an Element is read, when not as HTML.
fn text_state(open: &Open) -> Option<State> {
    match &*open.name {
        _ if open.is_foreign => None,
        "textarea" | "title" => Some(State::RcData),
        "iframe" | "noembed" | "noframes" | "style" | "xmp" => Some(State::RawText),
        "script" => Some(State::ScriptData),
        "plaintext" => Some(State::PlainText),
        _ => None,
    }
}

fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')
}

/// `name` in lower case.
pub fn lower(name: &str) -> Cow<'_, str> {
    match name.bytes().any(|b| b.is_ascii_uppercase()) {
        true => Cow::Owned(name.to_ascii_lowercase()),
        false => Cow::Borrowed(name),
    }
}

/// The name at the start of `rest`, which follows a `<` or `</`.
fn tag_name(rest: &str) -> &str {
    let end = rest.find(|c| is_blank(c) || matches!(c, '/' | '>'));
    &rest[..end.unwrap_or(rest.len())]
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    builder: GreenNodeBuilder<'static>,
    open: Vec<Open<'a>>,
    /// How many of `open` were so before `src`: they are not in the tree.
    given: usize,
    /// How few of them were open at any time.
    lowest: usize,
    /// Those of `given` after this many have to end before anything comes.
    floor: usize,
    /// Whether a text is right before `src`, in the innermost of `given`.
    follows_text: bool,
    /// Whether the last thing taken is a text.
    ends_in_text: bool,
    /// Something came while more than `floor` of them were open: it would
    /// stand in one of those.
    is_broken: bool,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str, open: Vec<Open<'a>>) -> Self {
        let mut builder = GreenNodeBuilder::new();
        builder.start_node(DOCUMENT.into());
        Self {
            src,
            pos: 0,
            builder,
            given: open.len(),
            lowest: open.len(),
            floor: open.len(),
            follows_text: false,
            ends_in_text: false,
            is_broken: false,
            open,
        }
    }

    /// Parses all of `src`, or up to `end`: then says whether markup starts
    /// right there.
    fn run(&mut self, end: Option<usize>) -> bool {
        let around = Rc::new(Around::default());
        let mut tokenizer = tokenizer(self.src, self.open.last(), around.clone());
        while let Some(Ok(mark)) = tokenizer.next() {
            let start = mark.range.start;
            if end.is_some_and(|end| end <= start) {
                self.text(start, around.sections.take());
                return end == Some(start);
            }
            self.text(start, around.sections.take());
            if let Some(state) = self.markup(&mark) {
                tokenizer.set_state(state);
            }
            let foreign = self.open.last().is_some_and(|open| open.foreign);
            around.foreign.set(foreign);
        }
        self.text(self.src.len(), around.sections.take());
        end.is_none()
    }

    fn finish(mut self) -> GreenNode {
        self.close_to(self.given.min(self.open.len()));
        self.builder.finish_node();
        self.builder.finish()
    }

    fn token(&mut self, kind: SyntaxKind, end: usize) {
        if end > self.pos {
            self.is_broken |= self.given > self.floor;
            self.ends_in_text = kind == TEXT;
            self.builder.token(kind.into(), &self.src[self.pos..end]);
            self.pos = end;
        }
    }

    /// Ends all open Elements from the one at `index`.
    fn close_to(&mut self, index: usize) {
        for _ in index.max(self.given)..self.open.len() {
            self.builder.finish_node();
        }
        self.open.truncate(index);
        self.given = self.given.min(index);
        self.lowest = self.lowest.min(index);
    }

    /// Whether the innermost open Element has such a name.
    fn is_last(&self, is: impl Fn(&str) -> bool) -> bool {
        self.open.last().is_some_and(|o| is(&o.name))
    }

    /// Takes all up to `end`, where the next markup starts, with so many CDATA
    /// sections.
    fn text(&mut self, end: usize, sections: usize) {
        const CLOSE: &str = "]]>";
        // It would join that one, also when it ends the `<head>`.
        self.is_broken |= end > self.pos && self.given > self.floor && self.follows_text;
        for _ in 0..sections {
            let Some(at) = self.src[self.pos..end].find(CDATA_START) else {
                break;
            };
            self.token(TEXT, self.pos + at);
            self.builder.start_node(CDATA.into());
            self.token(L_ANGLE_BANG_BRACKET_CDATA, self.pos + CDATA_START.len());
            let close = self.src[self.pos..end].find(CLOSE);
            let content_end = close.map_or(end, |i| self.pos + i);
            self.token(CDATA_TEXT, content_end);
            if close.is_some() {
                self.token(BRACKET_BRACKET_R_ANGLE, content_end + CLOSE.len());
            }
            self.builder.finish_node();
        }
        let text = &self.src[self.pos..end];
        let blank = text.trim_start_matches(is_blank).is_empty();
        if !blank && self.is_last(|n| n == "head") {
            self.close_to(self.open.len() - 1);
        }
        match blank && self.open.is_empty() {
            true => self.token(WHITESPACE, end),
            false => self.token(TEXT, end),
        }
    }

    /// Takes `mark`, and says how to read what follows it if not as before.
    fn markup(&mut self, mark: &Mark) -> Option<State> {
        let end = mark.range.end;
        match mark.kind {
            MarkKind::StartTag => return self.start_tag(end),
            MarkKind::EndTag => self.end_tag(end),
            MarkKind::Comment if self.src[self.pos..end].starts_with("<!--") => self.comment(end),
            MarkKind::Doctype => {
                let open = "<!DOCTYPE".len();
                self.declaration(DOCTYPE_DECL, L_ANGLE_BANG_DOCTYPE, open, DOCTYPE_INNER, end);
            }
            // What starts with `<!`, `</` or `<?` and is nothing else.
            MarkKind::Comment | MarkKind::Instruction => {
                self.declaration(PI, L_ANGLE_QUESTION, 2, PI_TEXT, end);
            }
        }
        None
    }

    fn comment(&mut self, end: usize) {
        self.builder.start_node(COMMENT.into());
        self.token(L_ANGLE_BANG_DASH_DASH, self.pos + 4);
        let rest = &self.src[self.pos..end];
        // `<!-->` and `<!--->` are whole comments, and one can end with the
        // file.
        let close = match rest {
            ">" | "->" => rest.len(),
            _ => ["-->", "--!>"]
                .iter()
                .find(|close| rest.ends_with(*close))
                .map_or(0, |close| close.len()),
        };
        self.token(COMMENT_TEXT, end - close);
        self.token(DASH_DASH_R_ANGLE, end);
        self.builder.finish_node();
    }

    fn declaration(
        &mut self,
        node: SyntaxKind,
        open: SyntaxKind,
        open_len: usize,
        inner: SyntaxKind,
        end: usize,
    ) {
        self.builder.start_node(node.into());
        self.token(open, self.pos + open_len);
        let rest = &self.src[self.pos..end];
        let (close, len) = match node {
            DOCTYPE_DECL => (R_ANGLE, usize::from(rest.ends_with('>'))),
            _ if rest.ends_with("?>") => (QUESTION_R_ANGLE, 2),
            _ => (QUESTION_R_ANGLE, usize::from(rest.ends_with('>'))),
        };
        self.token(inner, end - len);
        self.token(close, end);
        self.builder.finish_node();
    }

    /// Ends the Elements that `mark` ends, and nothing more.
    fn close_by(&mut self, mark: &Mark) {
        let tag = &self.src[mark.range.clone()];
        match mark.kind {
            MarkKind::StartTag => self.close_before(&lower(tag_name(&tag[1..]))),
            MarkKind::EndTag => {
                if let Some(index) = self.ended_by(&lower(tag_name(&tag[2..]))) {
                    self.close_to(index);
                }
            }
            _ => {}
        }
    }

    /// Ends the open Elements that the start tag of `name` ends.
    fn close_before(&mut self, name: &str) {
        if ends_foreign(name) {
            while self.open.last().is_some_and(|o| o.foreign) {
                self.close_to(self.open.len() - 1);
            }
        }
        if !self.open.last().is_some_and(|o| o.foreign) {
            self.close_for(name);
        }
    }

    fn start_tag(&mut self, end: usize) -> Option<State> {
        let name = lower(tag_name(&self.src[self.pos + 1..end]));
        self.close_before(&name);
        let open = Open::new(name, self.open.last());
        let empty = match open.is_foreign {
            true => self.src[..end].ends_with("/>"),
            false => is_void(&open.name),
        };
        if !empty && self.open.len() >= MAX_DEPTH {
            self.close_to(MAX_DEPTH - 1);
        }
        self.builder.start_node(ELEMENT.into());
        self.tag(if empty { EMPTY_TAG } else { START_TAG }, 1, end);
        if empty {
            self.builder.finish_node();
            return None;
        }
        let state = text_state(&open);
        self.open.push(open);
        state
    }

    /// Ends the open Elements whose end tag can be left out before the start
    /// tag of `name`.
    fn close_for(&mut self, name: &str) {
        if self.is_last(|n| n == "head") && !stands_in_head(name) {
            self.close_to(self.open.len() - 1);
        }
        match name {
            "li" => self.close_item(|n| n == "li"),
            "dd" | "dt" => self.close_item(|n| matches!(n, "dd" | "dt")),
            "option" | "optgroup" | "hr" => {
                if self.is_last(|n| n == "option") {
                    self.close_to(self.open.len() - 1);
                }
                if name != "option" && self.is_last(|n| n == "optgroup") {
                    self.close_to(self.open.len() - 1);
                }
            }
            "rb" | "rp" | "rt" | "rtc" => {
                while self.is_last(|n| {
                    matches!(n, "rb" | "rp" | "rt") || (n == "rtc" && matches!(name, "rb" | "rtc"))
                }) {
                    self.close_to(self.open.len() - 1);
                }
            }
            "td" | "th" => {
                self.close_in_table(|n| matches!(n, "td" | "th" | "caption" | "colgroup"))
            }
            "tr" => self.close_in_table(|n| matches!(n, "tr" | "caption" | "colgroup")),
            "col" => self.close_in_table(|n| n == "caption"),
            _ if is_table_part(name) => {
                self.close_in_table(|n| is_table_part(n) || n == "tr");
            }
            _ => {}
        }
        if closes_p(name) {
            self.close_p();
        }
        if is_heading(name) && self.is_last(is_heading) {
            self.close_to(self.open.len() - 1);
        }
    }

    fn close_p(&mut self) {
        let found = self.find(|n| n == "p", |o| o.is_scope() || &*o.name == "button");
        if let Some(index) = found {
            self.close_to(index);
        }
    }

    fn close_item(&mut self, is_item: impl Fn(&str) -> bool) {
        let ends = |o: &Open| {
            !matches!(&*o.name, "address" | "div" | "p") && (is_special(&o.name) || o.is_scope())
        };
        if let Some(index) = self.find(is_item, ends) {
            self.close_to(index);
        }
    }

    /// Ends the outermost of these in the innermost table.
    fn close_in_table(&mut self, is_part: impl Fn(&str) -> bool) {
        let table = self
            .open
            .iter()
            .rposition(|o| matches!(&*o.name, "table" | "template" | "html"));
        let Some(table) = table else { return };
        let inside = &self.open[table + 1..];
        if let Some(index) = inside.iter().position(|o| is_part(&o.name)) {
            self.close_to(table + 1 + index);
        }
    }

    /// The innermost open Element with such a name, unless one that `ends`
    /// the search comes first.
    fn find(&self, is: impl Fn(&str) -> bool, ends: impl Fn(&Open) -> bool) -> Option<usize> {
        for (index, open) in self.open.iter().enumerate().rev() {
            if !open.foreign && is(&open.name) {
                return Some(index);
            }
            if ends(open) {
                return None;
            }
        }
        None
    }

    /// The open Element that the end tag of `name` ends.
    fn ended_by(&self, name: &str) -> Option<usize> {
        for (index, open) in self.open.iter().enumerate().rev() {
            if !open.is_foreign {
                break;
            }
            if open.name == name {
                return Some(index);
            }
        }
        let is = |n: &str| n == name;
        match name {
            "body" | "html" => self.find(is, |o| &*o.name == "template"),
            "table" | "td" | "th" | "tr" => {
                self.find(is, |o| matches!(&*o.name, "table" | "template"))
            }
            _ if is_table_part(name) => self.find(is, |o| matches!(&*o.name, "table" | "template")),
            "template" => self.find(is, |_| false),
            "p" => self.find(is, |o| o.is_scope() || &*o.name == "button"),
            "li" => self.find(is, |o| o.is_scope() || matches!(&*o.name, "ol" | "ul")),
            _ if is_special(name) => self.find(is, |o| o.is_scope()),
            _ => self.find(is, |o| is_special(&o.name) || o.is_scope()),
        }
    }

    fn end_tag(&mut self, end: usize) {
        let name = lower(tag_name(&self.src[self.pos + 2..end]));
        let Some(index) = self.ended_by(&name) else {
            self.token(STRAY_END_TAG, end);
            return;
        };
        self.close_to(index + 1);
        self.tag(END_TAG, 2, end);
        self.close_to(index);
    }

    /// The tag up to `end`, of which `open_len` bytes stand before its name.
    fn tag(&mut self, kind: SyntaxKind, open_len: usize, end: usize) {
        self.builder.start_node(kind.into());
        let open = match kind {
            END_TAG => L_ANGLE_SLASH,
            _ => L_ANGLE,
        };
        self.token(open, self.pos + open_len);
        self.token(NAME, self.pos + tag_name(&self.src[self.pos..end]).len());
        let (close, close_len) = match self.src[self.pos..end].ends_with("/>") {
            true => (SLASH_R_ANGLE, 2),
            false => (R_ANGLE, 1),
        };
        let inside = end - close_len;
        while self.pos < inside {
            self.blank(inside);
            if self.pos < inside {
                self.attribute(inside, end);
            }
        }
        // An unquoted value can take the `/` of a `/>`.
        match self.pos > inside {
            true => self.token(R_ANGLE, end),
            false => self.token(close, end),
        }
        self.builder.finish_node();
    }

    /// Between Attributes a `/` is no more than a blank.
    fn blank(&mut self, end: usize) {
        let rest = &self.src[self.pos..end];
        let len = rest.len() - rest.trim_start_matches(|c| is_blank(c) || c == '/').len();
        self.token(WHITESPACE, self.pos + len);
    }

    /// One Attribute. `inside` is where the end of the tag starts, `end`
    /// where the tag ends.
    fn attribute(&mut self, inside: usize, end: usize) {
        self.builder.start_node(ATTRIBUTE.into());
        let rest = &self.src[self.pos..inside];
        // An `=` at the start belongs to the name.
        let name_end = rest
            .char_indices()
            .skip(1)
            .find(|(_, c)| is_blank(*c) || matches!(c, '/' | '='))
            .map_or(rest.len(), |(at, _)| at);
        self.token(NAME, self.pos + name_end);
        let after = &self.src[self.pos..inside];
        let blank = after.len() - after.trim_start_matches(is_blank).len();
        if after[blank..].starts_with('=') {
            self.token(WHITESPACE, self.pos + blank);
            self.token(EQ, self.pos + 1);
            let value = &self.src[self.pos..end - 1];
            let blank = value.len() - value.trim_start_matches(is_blank).len();
            self.token(WHITESPACE, self.pos + blank);
            let value = &value[blank..];
            let len = match value.chars().next() {
                Some(q @ ('"' | '\'')) => value[1..].find(q).map_or(value.len(), |i| i + 2),
                _ => value.find(is_blank).unwrap_or(value.len()),
            };
            self.token(STRING, self.pos + len);
        }
        self.builder.finish_node();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rowan::NodeOrToken;

    /// The tree in short: `p(T)` is a `<p>` with a text, `!` a comment, `?` a
    /// declaration, `[]` a CDATA section, `/x` an end tag without start tag.
    fn tree(src: &str) -> String {
        let root = SyntaxNode::new_root(parse(src));
        assert_eq!(root.text().to_string(), src);
        inside(&root)
    }

    fn inside(node: &SyntaxNode) -> String {
        let shown = node.children_with_tokens().filter_map(|child| match child {
            NodeOrToken::Token(t) if t.kind() == TEXT => Some("T".to_string()),
            NodeOrToken::Token(t) if t.kind() == STRAY_END_TAG => {
                Some(format!("/{}", tag_name(&t.text()[2..])))
            }
            NodeOrToken::Node(n) => match n.kind() {
                COMMENT => Some("!".to_string()),
                PI | DOCTYPE_DECL => Some("?".to_string()),
                CDATA => Some("[]".to_string()),
                ELEMENT => {
                    let tag = n.first_child().unwrap();
                    let name = tag
                        .children_with_tokens()
                        .find(|c| c.kind() == NAME)
                        .unwrap()
                        .to_string();
                    Some(match tag.kind() {
                        EMPTY_TAG => name,
                        _ => format!("{name}({})", inside(&n)),
                    })
                }
                _ => None,
            },
            _ => None,
        });
        shown.collect::<Vec<_>>().join(" ")
    }

    /// The Attributes of the first tag, as `name=value`.
    fn attributes(src: &str) -> Vec<String> {
        let root = SyntaxNode::new_root(parse(src));
        assert_eq!(root.text().to_string(), src);
        root.descendants()
            .filter(|n| n.kind() == ATTRIBUTE)
            .map(|n| {
                n.children_with_tokens()
                    .filter(|c| c.kind() != WHITESPACE)
                    .map(|c| c.to_string())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn nothing_is_added() {
        assert_eq!(tree("<!doctype html>\n<p>a</p>\n"), "? p(T)");
        assert_eq!(tree("<table><tr><td>a</table>"), "table(tr(td(T)))");
        assert_eq!(tree("a <b>b</b>"), "T b(T)");
        assert_eq!(tree(""), "");
    }

    #[test]
    fn left_out_end_tags() {
        for (src, expected) in [
            ("<p>a<p>b", "p(T) p(T)"),
            ("<p>a<div>b</div>", "p(T) div(T)"),
            ("<p><b>a<div>b</div></b>", "p(b(T)) div(T) /b"),
            (
                "<ul><li>a<li>b<ul><li>c</ul></ul>",
                "ul(li(T) li(T ul(li(T))))",
            ),
            ("<li><div><li>", "li(div()) li()"),
            ("<dl><dt>a<dd>b<dt>c</dl>", "dl(dt(T) dd(T) dt(T))"),
            (
                "<select><optgroup><option>a<option>b<optgroup></select>",
                "select(optgroup(option(T) option(T)) optgroup())",
            ),
            (
                "<table><caption>a<colgroup><col><thead><tr><th>a<th>b<tbody><tr><td>c<tr></table>",
                "table(caption(T) colgroup(col) thead(tr(th(T) th(T))) tbody(tr(td(T)) tr()))",
            ),
            (
                "<table><tr><td><table><tr><td>a</table>b<td>c</table>",
                "table(tr(td(table(tr(td(T))) T) td(T)))",
            ),
            ("<ruby>a<rp>(<rt>b<rp>)</ruby>", "ruby(T rp(T) rt(T) rp(T))"),
            (
                "<html><head><title>a</title><body>b",
                "html(head(title(T)) body(T))",
            ),
            ("<head><meta><p>a", "head(meta) p(T)"),
            ("<button><p>a</button>", "button(p(T))"),
            ("<p><button><p>a", "p(button(p(T)))"),
        ] {
            assert_eq!(tree(src), expected, "{src}");
        }
    }

    #[test]
    fn end_tags_without_start_tag() {
        assert_eq!(tree("<div>a</b></div>"), "div(T /b)");
        assert_eq!(tree("</p>a"), "/p T");
        assert_eq!(tree("<span><div>a</span></div>"), "span(div(T /span))");
        // It does not reach out of a table.
        assert_eq!(
            tree("<div><table><tr><td></div>a"),
            "div(table(tr(td(/div T))))"
        );
    }

    #[test]
    fn void_elements_and_slashes() {
        assert_eq!(tree("<br>a<br/>b<img src=x>"), "br T br T img");
        // The slash does not close an HTML tag.
        assert_eq!(tree("<div/>a</div>"), "div(T)");
        assert_eq!(tree("<svg><path/><g>a</g></svg>b"), "svg(path g(T)) T");
        assert_eq!(tree("<svg/>a"), "svg T");
    }

    #[test]
    fn text_that_is_no_markup() {
        assert_eq!(tree("<script>a<b></script>c"), "script(T) T");
        assert_eq!(
            tree("<TITLE><b></title><style><i></STYLE >"),
            "TITLE(T) style(T)"
        );
        assert_eq!(tree("<textarea><p></textarea>"), "textarea(T)");
        assert_eq!(tree("a < b <3 &nope; <"), "T");
        assert_eq!(tree("<script><p>"), "script(T)");
        // In an SVG these are ordinary Elements.
        assert_eq!(
            tree("<svg><title><b>a</b></title><style/></svg>"),
            "svg(title(b(T)) style)"
        );
    }

    #[test]
    fn svg_and_mathml() {
        assert_eq!(
            tree("<svg><![CDATA[a>b]]>c<![CDATA[]]></svg>"),
            "svg([] T [])"
        );
        assert_eq!(tree("<p><![CDATA[a]]></p>"), "p(?)");
        assert_eq!(
            tree("<svg><foreignObject><p>a<p>b</p></foreignObject></svg>"),
            "svg(foreignObject(p(T) p(T)))"
        );
        assert_eq!(tree("<svg><g><p>a"), "svg(g()) p(T)");
        assert_eq!(tree("<div><svg></div>a"), "div(svg()) T");
        assert_eq!(
            tree("<math><mi>x</mi><mspace/></math>"),
            "math(mi(T) mspace)"
        );
    }

    #[test]
    fn comments_and_declarations() {
        assert_eq!(
            tree("<!--a--b--><!--><!---><!--a--!><p><!--a"),
            "! ! ! ! p(!)"
        );
        assert_eq!(tree("<!x><?php a ?></ x><?>"), "? ? ? ?");
        assert_eq!(tree("<p><!DOCTYPE></p>"), "p(?)");
    }

    #[test]
    fn tags_cut_off_by_the_end() {
        assert_eq!(tree("a<b"), "T");
        assert_eq!(tree("<p>a</p"), "p(T)");
        assert_eq!(tree("<svg><![CDATA[a]]><a b='<![CDATA[c]]>"), "svg([] T)");
        assert_eq!(tree("<svg><![CDATA[a]]><![CDATA["), "svg([] [])");
        assert_eq!(tree("<p title='a>"), "T");
    }

    #[test]
    fn attribute_forms() {
        assert_eq!(
            attributes(r#"<a b c=d e="f>" g='h' i = j k= >"#),
            ["b", "c=d", "e=\"f>\"", "g='h'", "i=j", "k="]
        );
        assert_eq!(attributes("<a href=x/>"), ["href=x/"]);
        assert_eq!(attributes("<a b/>"), ["b"]);
        assert_eq!(attributes("<a b/c =d ==e>"), ["b", "c=d", "==e"]);
        assert_eq!(attributes("<a\r\n b='1'\r\n c=2>\r\nx"), ["b='1'", "c=2"]);
        assert_eq!(attributes("<a é=ü b=>"), ["é=ü", "b="]);
        assert_eq!(attributes("</a b>"), Vec::<String>::new());
    }

    #[test]
    fn places_stay_right_after_line_ends_and_wide_letters() {
        assert_eq!(
            tree("é\r\n<p>\r漢&amp;\0</p>\r\n<!--漢\r\n-->x"),
            "T p(T) ! T"
        );
    }

    #[test]
    fn deeper_than_the_limit() {
        let src = "<div>".repeat(MAX_DEPTH + 5) + &"</div>".repeat(MAX_DEPTH + 5);
        let root = SyntaxNode::new_root(parse(&src));
        assert_eq!(root.text().to_string(), src);
    }

    /// Each test of `spike/corpus/html/` (`spike/corpus/fetch.sh`) comes back
    /// byte for byte; not part of the default test run.
    #[test]
    #[ignore]
    fn html5lib_roundtrip() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spike/corpus/html");
        let mut count = 0;
        let mut dirs = vec![std::path::PathBuf::from(root)];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(dir).expect("run spike/corpus/fetch.sh first") {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let Ok(file) = std::fs::read_to_string(&path) else {
                    continue;
                };
                for case in file.split("#data\n").skip(1) {
                    let src = case.split("\n#errors").next().unwrap();
                    let root = SyntaxNode::new_root(parse(src));
                    assert_eq!(root.text().to_string(), src, "{}", path.display());
                    count += 1;
                }
            }
        }
        assert!(count > 1500, "only {count} tests");
    }
}
