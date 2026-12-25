//! rowan syntax layer: the `SyntaxKind` vocabulary and `Language` impl shared
//! by every Source format tagy-core parses. HTML uses the kinds of XML and
//! one more; Markdown needs no syntax tree.

pub mod html;
#[allow(dead_code)] // The Session uses it from task 2 of its plan on.
pub mod markdown;
pub mod xml;

/// The **Source format** of a document: which parser reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFormat {
    Xml,
    Html,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
pub enum SyntaxKind {
    // Tokens (leaves), every byte of the source lands in exactly one of these.
    WHITESPACE,
    TEXT,   // character data outside markup
    NAME,   // a Name production (tag name, attr name, PI target, ...)
    EQ,     // '='
    STRING, // a quoted attribute value, including the quotes

    L_ANGLE_BANG_DASH_DASH, // "<!--"
    DASH_DASH_R_ANGLE,      // "-->"
    COMMENT_TEXT,
    L_ANGLE_QUESTION, // "<?"
    QUESTION_R_ANGLE, // "?>"
    PI_TEXT,
    L_ANGLE_BANG_BRACKET_CDATA, // "<![CDATA["
    BRACKET_BRACKET_R_ANGLE,    // "]]>"
    CDATA_TEXT,
    L_ANGLE,              // '<'
    L_ANGLE_SLASH,        // "</"
    SLASH_R_ANGLE,        // "/>"
    R_ANGLE,              // '>'
    L_ANGLE_BANG_DOCTYPE, // "<!DOCTYPE"
    L_BRACKET,            // '['
    R_BRACKET,            // ']'
    DOCTYPE_INNER,        // raw bytes of a DOCTYPE's internal subset or external id,
    // opaque for M1 — no markup-declaration grammar
    STRAY_END_TAG, // a whole HTML end tag that closes nothing

    // Nodes.
    DOCUMENT,
    XML_DECL,
    DOCTYPE_DECL,
    ELEMENT,
    START_TAG,
    END_TAG,
    EMPTY_TAG,
    ATTRIBUTE,
    COMMENT,
    PI,
    CDATA,
}

use SyntaxKind::*;

impl From<SyntaxKind> for rowan::SyntaxKind {
    fn from(kind: SyntaxKind) -> Self {
        Self(kind as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lang {}
impl rowan::Language for Lang {
    type Kind = SyntaxKind;
    fn kind_from_raw(raw: rowan::SyntaxKind) -> SyntaxKind {
        assert!(raw.0 <= CDATA as u16);
        unsafe { std::mem::transmute::<u16, SyntaxKind>(raw.0) }
    }
    fn kind_to_raw(kind: SyntaxKind) -> rowan::SyntaxKind {
        kind.into()
    }
}

pub type SyntaxNode = rowan::SyntaxNode<Lang>;
#[allow(dead_code)]
pub type SyntaxToken = rowan::SyntaxToken<Lang>;
