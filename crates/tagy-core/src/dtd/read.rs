//! Reads a DTD: puts in what its parameter entities stand for and collects
//! what it declares. The first declaration of a thing wins, as XML says, so
//! the part inside the document is read before the one outside.

use super::model::{
    Attribute, AttributeDefault, AttributeKind, Content, Dtd, Name, Occurs, Particle, ParticleKind,
};
use super::order::{Order, MAX_WORK};
use super::{Files, Place};
use crate::reason::Reason;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// How many bytes all entities together may put in. That of SVG 1.1, a
/// large one, needs a twentieth.
const MAX_PUT_IN: usize = 8 << 20;
const MAX_FILES: usize = 100;
/// Of entities in entities, and of groups in groups.
const MAX_DEPTH: usize = 64;

/// Why reading ended early.
#[derive(Debug, PartialEq)]
pub(super) enum Stop {
    /// This file is needed first.
    Needs(String),
    Failed(Reason),
    /// Not as the grammar says; whoever knows the line makes it `Failed`.
    Syntax,
}

type Done<T = ()> = Result<T, Stop>;

#[derive(Clone)]
enum Parameter {
    Text(Rc<str>),
    /// Where it is, as written, and the place of the file that says so.
    File(Rc<str>, Rc<str>),
}

/// `subset` is what the DOCTYPE has in `[ ]`, and `outside` what it names.
pub(super) fn read(
    files: &Files,
    document: &str,
    subset: Option<&str>,
    outside: Option<&str>,
) -> Done<Dtd> {
    let mut reader = Reader {
        files,
        parameters: HashMap::new(),
        dtd: Dtd::default(),
        attributes: HashSet::new(),
        put_in: 0,
        opened: 0,
    };
    if let Some(subset) = subset {
        let read = reader.declarations(subset, &document.into(), 0);
        read.map_err(|(stop, at)| match stop {
            Stop::Syntax => Stop::Failed(Reason::SubsetBroken(line(subset, at))),
            other => other,
        })?;
    }
    if let Some(outside) = outside {
        reader.file(outside, document, 0)?;
    }
    let mut work = MAX_WORK;
    for element in &mut reader.dtd.elements {
        if let Some(Content::Children(content)) = &element.content {
            let order = Order::new(content, &mut work);
            element.order = Some(order.ok_or(Stop::Failed(Reason::DtdTooLarge))?);
        }
        let attributes = &mut element.attributes;
        attributes.sort_unstable_by_key(|attribute| attribute.name);
        let required = |at: &usize| attributes[*at].default == AttributeDefault::Required;
        element.required = (0..attributes.len()).filter(required).collect();
    }
    Ok(reader.dtd)
}

fn line(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

struct Reader<'a> {
    files: &'a Files,
    parameters: HashMap<Box<str>, Parameter>,
    dtd: Dtd,
    /// Those that are declared, with their Element.
    attributes: HashSet<(Name, Name)>,
    put_in: usize,
    opened: usize,
}

impl Reader<'_> {
    /// The text of a file, without its `<?xml … ?>`, and its place.
    fn open(&mut self, written: &str, base: &str) -> Done<(Rc<str>, Rc<str>)> {
        self.opened += 1;
        if self.opened > MAX_FILES {
            return Err(Stop::Failed(Reason::DtdTooLarge));
        }
        let place = Place::of(written, base);
        let text = self.files.get(&place)?;
        let has_head = text.starts_with("<?xml") && text[5..].starts_with(char::is_whitespace);
        let text = match text.find("?>") {
            // Its lines stay counted.
            Some(end) if has_head => {
                let lines = text[..end].matches('\n').count();
                Rc::from("\n".repeat(lines) + &text[end + 2..])
            }
            _ => text,
        };
        Ok((text, place.name().into()))
    }

    fn file(&mut self, written: &str, base: &str, depth: usize) -> Done {
        let (text, place) = self.open(written, base)?;
        let read = self.declarations(&text, &place, depth);
        read.map_err(|(stop, at)| match stop {
            Stop::Syntax => Stop::Failed(Reason::DtdBroken(place.to_string(), line(&text, at))),
            other => other,
        })
    }

    /// An error comes with its place in `text`.
    fn declarations(
        &mut self,
        text: &str,
        base: &Rc<str>,
        depth: usize,
    ) -> Result<(), (Stop, usize)> {
        let mut at = 0;
        let mut included = 0;
        while at < text.len() {
            match self.declaration(&text[at..], base, depth, &mut included) {
                Ok(length) => at += length,
                Err(stop) => return Err((stop, at)),
            }
        }
        match included {
            0 => Ok(()),
            _ => Err((Stop::Syntax, at)),
        }
    }

    /// Reads what is at the start of `rest` and returns its length.
    /// `included` is how many `<![INCLUDE[` are open.
    fn declaration(
        &mut self,
        rest: &str,
        base: &Rc<str>,
        depth: usize,
        included: &mut usize,
    ) -> Done<usize> {
        let spaces = rest.len() - rest.trim_start().len();
        if spaces > 0 {
            return Ok(spaces);
        }
        if rest.starts_with("<!--") {
            return after(rest, 4, "-->");
        }
        if rest.starts_with("<?") {
            return after(rest, 2, "?>");
        }
        if rest.starts_with("]]>") && *included > 0 {
            *included -= 1;
            return Ok(3);
        }
        if let Some(section) = rest.strip_prefix("<![") {
            let start = section.find('[').ok_or(Stop::Syntax)?;
            let keyword = self.put_in(&section[..start], depth)?;
            let start = 3 + start + 1;
            return match keyword.trim() {
                "INCLUDE" => {
                    *included += 1;
                    Ok(start)
                }
                "IGNORE" => Ok(start + ignored(&rest[start..])?),
                _ => Err(Stop::Syntax),
            };
        }
        if let Some((name, length)) = reference(rest) {
            match self.parameter(name, depth)? {
                Parameter::Text(text) => self
                    .declarations(&text, base, depth + 1)
                    .map_err(|(stop, _)| stop)?,
                Parameter::File(written, base) => self.file(&written, &base, depth + 1)?,
            }
            return Ok(length);
        }
        let end = declaration_end(rest)?;
        let body = rest[..end].strip_prefix("<!").ok_or(Stop::Syntax)?;
        let body = self.put_in(body, depth)?;
        let mut cursor = Cursor { rest: &body };
        if cursor.word("ENTITY") {
            self.entity(&mut cursor, base, depth)?;
        } else if cursor.word("ELEMENT") {
            self.element(&mut cursor)?;
        } else if cursor.word("ATTLIST") {
            self.attributes(&mut cursor)?;
        } else if !cursor.word("NOTATION") {
            return Err(Stop::Syntax);
        }
        Ok(end + 1)
    }

    fn parameter(&mut self, name: &str, depth: usize) -> Done<Parameter> {
        let parameter = self.parameters.get(name).ok_or(Stop::Syntax)?.clone();
        if let Parameter::Text(text) = &parameter {
            self.put_in += text.len();
        }
        if depth >= MAX_DEPTH || self.put_in > MAX_PUT_IN {
            return Err(Stop::Failed(Reason::DtdTooLarge));
        }
        Ok(parameter)
    }

    /// The text that a parameter entity stands for.
    fn parameter_text(&mut self, name: &str, depth: usize) -> Done<Rc<str>> {
        match self.parameter(name, depth)? {
            Parameter::Text(text) => Ok(text),
            Parameter::File(written, base) => {
                let text = self.open(&written, &base)?.0;
                self.put_in += text.len();
                Ok(text)
            }
        }
    }

    /// `text`, a part of a declaration, with its parameter entities put in,
    /// but for those in quotes.
    fn put_in(&mut self, text: &str, depth: usize) -> Done<String> {
        let mut out = String::with_capacity(text.len());
        let mut quote = None;
        let mut rest = text;
        while let Some(at) = rest.find(['%', '"', '\'']) {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some((name, length)) = reference(rest).filter(|_| quote.is_none()) {
                let text = self.parameter_text(name, depth)?;
                let text = self.put_in(&text, depth + 1)?;
                out.extend([" ", &text, " "]);
                rest = &rest[length..];
                continue;
            }
            let found = rest.as_bytes()[0];
            if found != b'%' {
                match quote {
                    None => quote = Some(found),
                    Some(open) if open == found => quote = None,
                    Some(_) => {}
                }
            }
            out.push_str(&rest[..1]);
            rest = &rest[1..];
        }
        out.push_str(rest);
        Ok(out)
    }

    /// What an entity stands for: its value with the parameter entities and
    /// the characters given by number put in.
    fn value(&mut self, written: &str, depth: usize) -> Done<String> {
        let mut out = String::with_capacity(written.len());
        let mut rest = written;
        while let Some(at) = rest.find(['%', '&']) {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            if let Some((name, length)) = reference(rest) {
                let text = self.parameter_text(name, depth)?;
                out.push_str(&self.value(&text, depth + 1)?);
                rest = &rest[length..];
            } else if let Some(number) = rest.strip_prefix("&#") {
                let end = number.find(';').ok_or(Stop::Syntax)?;
                let digits = &number[..end];
                let code = match digits.strip_prefix('x') {
                    Some(digits) => u32::from_str_radix(digits, 16),
                    None => digits.parse(),
                };
                let character = code.ok().and_then(char::from_u32);
                out.push(character.ok_or(Stop::Syntax)?);
                rest = &number[end + 1..];
            } else {
                out.push_str(&rest[..1]);
                rest = &rest[1..];
            }
        }
        out.push_str(rest);
        Ok(out)
    }

    fn entity(&mut self, cursor: &mut Cursor, base: &Rc<str>, depth: usize) -> Done {
        let is_parameter = cursor.take("%");
        let name = cursor.name()?;
        let place = if cursor.word("SYSTEM") {
            Some(cursor.quoted()?)
        } else if cursor.word("PUBLIC") {
            cursor.quoted()?;
            Some(cursor.quoted()?)
        } else {
            None
        };
        let value = match place {
            Some(place) => Parameter::File(place.into(), base.clone()),
            None => Parameter::Text(self.value(cursor.quoted()?, depth)?.into()),
        };
        if is_parameter {
            cursor.end()?;
            self.parameters.entry(name.into()).or_insert(value);
            return Ok(());
        }
        if place.is_some() && cursor.word("NDATA") {
            cursor.name()?;
        }
        cursor.end()?;
        if let Parameter::Text(text) = value {
            if self.is_text(&text) {
                self.dtd.texts.insert(name.into());
            }
        }
        Ok(())
    }

    /// Whether an entity with this value puts in no Element.
    fn is_text(&self, value: &str) -> bool {
        let known = |rest: &str| {
            let name = rest.split(';').next().unwrap_or_default();
            name.starts_with('#') || self.dtd.texts.contains(name)
        };
        !value.contains('<') && value.split('&').skip(1).all(known)
    }

    fn element(&mut self, cursor: &mut Cursor) -> Done {
        let name = self.dtd.number(cursor.name()?);
        let content = if cursor.word("EMPTY") {
            Content::Empty
        } else if cursor.word("ANY") {
            Content::Any
        } else {
            cursor.expect("(")?;
            if cursor.take("#PCDATA") {
                let mut names = Vec::new();
                while cursor.take("|") {
                    names.push(self.dtd.number(cursor.name()?));
                }
                cursor.expect(")")?;
                if !cursor.take("*") && !names.is_empty() {
                    return Err(Stop::Syntax);
                }
                Content::Mixed(names)
            } else {
                Content::Children(self.group(cursor, 0)?)
            }
        };
        cursor.end()?;
        let element = &mut self.dtd.elements[name as usize];
        element.content.get_or_insert(content);
        Ok(())
    }

    /// The `(` is taken already.
    fn group(&mut self, cursor: &mut Cursor, depth: usize) -> Done<Particle> {
        if depth >= MAX_DEPTH {
            return Err(Stop::Failed(Reason::DtdTooLarge));
        }
        let mut parts = Vec::new();
        let mut separator = None;
        loop {
            parts.push(if cursor.take("(") {
                self.group(cursor, depth + 1)?
            } else {
                let kind = ParticleKind::Name(self.dtd.number(cursor.name()?));
                let occurs = cursor.occurs();
                Particle { kind, occurs }
            });
            if cursor.take(")") {
                break;
            }
            let next = [",", "|"].into_iter().find(|s| cursor.take(s));
            if next.is_none() || separator.is_some_and(|before| Some(before) != next) {
                return Err(Stop::Syntax);
            }
            separator = next;
        }
        let kind = match separator {
            Some("|") => ParticleKind::Choice(parts),
            _ => ParticleKind::Sequence(parts),
        };
        let occurs = cursor.occurs();
        Ok(Particle { kind, occurs })
    }

    fn attributes(&mut self, cursor: &mut Cursor) -> Done {
        let element = self.dtd.number(cursor.name()?);
        while cursor.end().is_err() {
            let name = cursor.name()?;
            let kind = cursor.attribute_kind()?;
            let default = if cursor.word("#REQUIRED") {
                AttributeDefault::Required
            } else if cursor.word("#IMPLIED") {
                AttributeDefault::Implied
            } else if cursor.word("#FIXED") {
                AttributeDefault::Fixed(cursor.quoted()?.into())
            } else {
                cursor.quoted()?;
                AttributeDefault::Value
            };
            let name = self.dtd.number(name);
            if self.attributes.insert((element, name)) {
                let attributes = &mut self.dtd.elements[element as usize].attributes;
                attributes.push(Attribute {
                    name,
                    kind,
                    default,
                });
            }
        }
        Ok(())
    }
}

/// The length up to and with `end`, which comes after `from`.
fn after(rest: &str, from: usize, end: &str) -> Done<usize> {
    let at = rest[from..].find(end).ok_or(Stop::Syntax)?;
    Ok(from + at + end.len())
}

/// The name in a `%name;` at the start, and the length of it all.
fn reference(rest: &str) -> Option<(&str, usize)> {
    let name = rest.strip_prefix('%')?;
    let end = name.find(ends_name)?;
    (end > 0 && name[end..].starts_with(';')).then(|| (&name[..end], end + 2))
}

/// The length of what an `<![IGNORE[` leaves out, with its `]]>`.
fn ignored(text: &str) -> Done<usize> {
    let mut depth = 1;
    let mut at = 0;
    while depth > 0 {
        let rest = &text[at..];
        let next = rest.find(['<', ']']).ok_or(Stop::Syntax)?;
        let rest = &rest[next..];
        let (change, length) = match rest {
            _ if rest.starts_with("<![") => (1, 3),
            _ if rest.starts_with("]]>") => (-1, 3),
            _ => (0, 1),
        };
        depth += change;
        at += next + length;
    }
    Ok(at)
}

/// Where the `>` of a declaration is: the first that is not in quotes.
fn declaration_end(rest: &str) -> Done<usize> {
    let mut quote = None;
    for (at, byte) in rest.bytes().enumerate() {
        match (quote, byte) {
            (None, b'>') => return Ok(at),
            (None, b'"' | b'\'') => quote = Some(byte),
            (Some(open), _) if open == byte => quote = None,
            _ => {}
        }
    }
    Err(Stop::Syntax)
}

fn ends_name(c: char) -> bool {
    c.is_whitespace() || "()|,?*+\"'<>%;&#=[]".contains(c)
}

/// Goes through a declaration. Everything but `occurs` passes the spaces
/// before what it takes.
pub(super) struct Cursor<'a> {
    pub rest: &'a str,
}

impl<'a> Cursor<'a> {
    pub fn take(&mut self, what: &str) -> bool {
        let rest = self.rest.trim_start().strip_prefix(what);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn expect(&mut self, what: &str) -> Done {
        self.take(what).then_some(()).ok_or(Stop::Syntax)
    }

    /// `take`, but not the start of a longer word.
    pub fn word(&mut self, word: &str) -> bool {
        let before = self.rest;
        let taken = self.take(word) && self.rest.chars().next().is_none_or(ends_name);
        if !taken {
            self.rest = before;
        }
        taken
    }

    pub fn name(&mut self) -> Done<&'a str> {
        let rest = self.rest.trim_start();
        let end = rest.find(ends_name).unwrap_or(rest.len());
        if end == 0 {
            return Err(Stop::Syntax);
        }
        self.rest = &rest[end..];
        Ok(&rest[..end])
    }

    pub fn quoted(&mut self) -> Done<&'a str> {
        let rest = self.rest.trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
        let rest = &rest[quote.ok_or(Stop::Syntax)?.len_utf8()..];
        let end = rest.find(quote.unwrap_or_default()).ok_or(Stop::Syntax)?;
        self.rest = &rest[end + 1..];
        Ok(&rest[..end])
    }

    fn end(&self) -> Done {
        let at_end = self.rest.trim_start().is_empty();
        at_end.then_some(()).ok_or(Stop::Syntax)
    }

    fn occurs(&mut self) -> Occurs {
        let occurs = match self.rest.as_bytes().first() {
            Some(b'?') => Occurs::Optional,
            Some(b'*') => Occurs::Any,
            Some(b'+') => Occurs::Some,
            _ => return Occurs::Once,
        };
        self.rest = &self.rest[1..];
        occurs
    }

    fn attribute_kind(&mut self) -> Done<AttributeKind> {
        for (word, kind) in [
            ("CDATA", AttributeKind::Text),
            ("ID", AttributeKind::Id),
            ("IDREF", AttributeKind::IdRef),
            ("IDREFS", AttributeKind::IdRefs),
            ("ENTITY", AttributeKind::Name),
            ("ENTITIES", AttributeKind::Names),
            ("NMTOKEN", AttributeKind::Token),
            ("NMTOKENS", AttributeKind::Tokens),
        ] {
            if self.word(word) {
                return Ok(kind);
            }
        }
        let _ = self.word("NOTATION");
        self.expect("(")?;
        let mut values = vec![self.name()?.into()];
        while self.take("|") {
            values.push(self.name()?.into());
        }
        self.expect(")")?;
        Ok(AttributeKind::OneOf(values))
    }
}
