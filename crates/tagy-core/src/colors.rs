//! **Syntax colors**: which part of a text is a tag, a name, a value and so
//! on. The hosts say which color each kind has.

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
