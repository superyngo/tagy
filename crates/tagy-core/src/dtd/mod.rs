//! The DTD of a document, for **Validate** (M32): which one the DOCTYPE
//! names, the files it needs, and what it declares. The core reads no file:
//! it asks the host for one after the other.

mod model;
mod order;
mod read;

use crate::reason::Reason;
pub(crate) use model::{Attribute, AttributeDefault, AttributeKind, Content, Dtd, Element, Name};
pub(crate) use order::START;
use read::{Cursor, Stop};
use std::collections::HashMap;
use std::rc::Rc;

/// Why the host has no text for a **Resource request**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ResourceError {
    NotFound,
    /// It is there, but no file, too large, or may not be read.
    Unreadable,
    /// The host never reads the files beside the document: a web page.
    NoFiles,
}

/// Those that every host has, by the end of their address: what is before it is
/// `http://` or `https://`.
const BUILT_IN: [(&str, &str); 3] = [
    (
        "www.apple.com/DTDs/PropertyList-1.0.dtd",
        include_str!("plist.dtd"),
    ),
    (
        "www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd",
        include_str!("svg11.dtd"),
    ),
    (
        "www.w3.org/Graphics/SVG/1.1/DTD/svg11-flat.dtd",
        include_str!("svg11.dtd"),
    ),
];

/// Where a file is.
#[derive(Debug, PartialEq)]
enum Place {
    /// A path on the computer.
    Path(String),
    /// Anything else. tagy never fetches it, so that nobody learns that the
    /// document was opened.
    Address(String),
}

impl Place {
    /// `written` in the file at `base`.
    fn of(written: &str, base: &str) -> Self {
        if let Some(path) = written.strip_prefix("file://") {
            let path = path.strip_prefix("localhost").unwrap_or(path);
            return match path.starts_with('/') && !is_share(path) {
                true => Self::Path(path.into()),
                false => Self::Address(written.into()),
            };
        }
        // A computer in the network, also on Windows.
        if has_scheme(written) || is_share(written) {
            return Self::Address(written.into());
        }
        let is_absolute = written.starts_with(['/', '\\'])
            || written.get(1..).is_some_and(|rest| rest.starts_with(':'));
        let folder = base.rfind(['/', '\\']).map_or("", |at| &base[..=at]);
        let place = match is_absolute {
            true => written.to_string(),
            false => format!("{folder}{}", written.strip_prefix("./").unwrap_or(written)),
        };
        match has_scheme(base) {
            true => Self::Address(place),
            false => Self::Path(place),
        }
    }

    fn name(&self) -> &str {
        let (Self::Path(name) | Self::Address(name)) = self;
        name
    }
}

/// `http:` and the like, but not the `C:` of a path.
fn has_scheme(place: &str) -> bool {
    place.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    })
}

fn is_share(place: &str) -> bool {
    let mut start = place.chars();
    let mut slash = || start.next().is_some_and(|c| c == '/' || c == '\\');
    slash() && slash()
}

/// What the host gave, by path. Each file is asked for once.
#[derive(Debug, Default)]
struct Files(HashMap<String, Result<Rc<str>, ResourceError>>);

impl Files {
    fn get(&self, place: &Place) -> Result<Rc<str>, Stop> {
        let failed = |reason: fn(String) -> Reason| {
            let name = place.name().to_string();
            Err(Stop::Failed(reason(name)))
        };
        let path = match place {
            Place::Path(path) => path,
            Place::Address(address) => {
                let end = address.strip_prefix("http://");
                let end = end.or_else(|| address.strip_prefix("https://"));
                let known = BUILT_IN.iter().find(|(known, _)| Some(*known) == end);
                return match known {
                    Some((_, text)) => Ok((*text).into()),
                    None => failed(Reason::DtdNotFetched),
                };
            }
        };
        match self.0.get(path) {
            None => Err(Stop::Needs(path.clone())),
            Some(Ok(text)) => Ok(text.clone()),
            Some(Err(ResourceError::NotFound)) => failed(Reason::DtdNotFound),
            Some(Err(ResourceError::Unreadable)) => failed(Reason::DtdUnreadable),
            Some(Err(ResourceError::NoFiles)) => failed(Reason::DtdNoFiles),
        }
    }
}

/// UTF-8, UTF-16 with its mark, or the Latin-1 that the file says it is.
fn decode(bytes: &[u8]) -> Option<String> {
    let wide = |of: fn([u8; 2]) -> u16| {
        let units = bytes[2..].as_chunks().0.iter().map(|&two| of(two));
        String::from_utf16(&units.collect::<Vec<_>>()).ok()
    };
    match bytes {
        [0xff, 0xfe, ..] => return wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => return wide(u16::from_be_bytes),
        _ => {}
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Some(text.strip_prefix('\u{feff}').unwrap_or(text).into());
    }
    let latin: String = bytes.iter().map(|&byte| char::from(byte)).collect();
    let head = latin.strip_prefix("<?xml")?.split("?>").next()?;
    let says_so = head.to_ascii_lowercase().contains("iso-8859-1");
    says_so.then_some(latin)
}

/// The DTD of the open document.
#[derive(Debug, Default)]
pub(crate) struct Schema {
    files: Files,
    /// The DOCTYPE that `state` is for.
    doctype: Option<String>,
    state: State,
}

#[derive(Debug, Default)]
enum State {
    /// The document names no DTD and has none.
    #[default]
    None,
    Needs(String),
    Failed(Reason),
    Read(Dtd),
}

impl Schema {
    /// The file the host has to give next.
    pub fn request(&self) -> Option<&str> {
        match &self.state {
            State::Needs(path) => Some(path),
            _ => None,
        }
    }

    /// The DTD, and the root Element that the DOCTYPE names. None when it
    /// declares no Element: a DOCTYPE only for entities says nothing about
    /// the others.
    pub fn dtd(&self) -> Option<(&Dtd, &str)> {
        let State::Read(dtd) = &self.state else {
            return None;
        };
        let declares = dtd.elements.iter().any(|element| element.content.is_some());
        let root = Cursor {
            rest: self.doctype.as_deref()?,
        }
        .name()
        .ok()?;
        declares.then_some((dtd, root))
    }

    /// Why there is no DTD, though the document wants one.
    pub fn failure(&self) -> Option<&Reason> {
        match &self.state {
            State::Failed(reason) => Some(reason),
            _ => None,
        }
    }

    /// Reads the DTD when the DOCTYPE is another than before. `doctype` is
    /// what is between `<!DOCTYPE` and its `>`, and `document` the place of
    /// the document.
    pub fn update(&mut self, doctype: Option<&str>, document: &str) {
        if self.doctype.as_deref() != doctype {
            self.doctype = doctype.map(String::from);
            self.read(document);
        }
    }

    /// Takes the answer to `request`, and no other. Whether that was the last
    /// one needed.
    pub fn loaded(
        &mut self,
        path: String,
        answer: Result<Vec<u8>, ResourceError>,
        document: &str,
    ) -> bool {
        if self.request() != Some(&path) {
            return false;
        }
        let text = answer.and_then(|bytes| decode(&bytes).ok_or(ResourceError::Unreadable));
        self.files.0.insert(path, text.map(Rc::from));
        self.read(document);
        self.request().is_none()
    }

    fn read(&mut self, document: &str) {
        let doctype = self.doctype.as_deref().unwrap_or_default();
        self.state = match parts(doctype) {
            Ok((None, None)) => State::None,
            Ok((outside, subset)) => match read::read(&self.files, document, subset, outside) {
                Ok(dtd) => State::Read(dtd),
                Err(Stop::Needs(path)) => State::Needs(path),
                Err(Stop::Failed(reason)) => State::Failed(reason),
                Err(Stop::Syntax) => State::Failed(Reason::DoctypeBroken),
            },
            Err(_) => State::Failed(Reason::DoctypeBroken),
        };
    }
}

/// What a DOCTYPE names, and what it has in `[ ]`.
fn parts(doctype: &str) -> Result<(Option<&str>, Option<&str>), Stop> {
    let mut cursor = Cursor { rest: doctype };
    if cursor.rest.is_empty() {
        return Ok((None, None));
    }
    cursor.name()?;
    let mut outside = None;
    if cursor.word("SYSTEM") {
        outside = Some(cursor.quoted()?);
    } else if cursor.word("PUBLIC") {
        cursor.quoted()?;
        // HTML may leave the address out; XML may not.
        outside = Some(cursor.quoted()?);
    }
    let mut subset = None;
    if cursor.take("[") {
        let end = cursor.rest.rfind(']').ok_or(Stop::Syntax)?;
        subset = Some(&cursor.rest[..end]);
        cursor.rest = &cursor.rest[end + 1..];
    }
    match cursor.rest.trim().is_empty() {
        true => Ok((outside, subset)),
        false => Err(Stop::Syntax),
    }
}

#[cfg(test)]
mod tests;
