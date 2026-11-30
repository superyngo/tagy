//! SyntaxKind for the spike XML profile. Throwaway; see docs/plan/2026-11-30-o4-spike.md.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
#[allow(non_camel_case_types)]
pub enum SyntaxKind {
    // Tokens (leaves), every byte of the source lands in exactly one of these.
    WHITESPACE,
    TEXT,       // character data outside markup
    NAME,       // a Name production (tag name, attr name, PI target, ...)
    EQ,         // '='
    STRING,     // a quoted attribute value, including the quotes
    ERROR_TOKEN, // unparsed bytes consumed during error recovery (lenient only)

    L_ANGLE_BANG_DASH_DASH, // "<!--"
    DASH_DASH_R_ANGLE,      // "-->"
    COMMENT_TEXT,
    L_ANGLE_QUESTION, // "<?"
    QUESTION_R_ANGLE, // "?>"
    PI_TEXT,
    L_ANGLE_BANG_BRACKET_CDATA, // "<![CDATA["
    BRACKET_BRACKET_R_ANGLE,   // "]]>"
    CDATA_TEXT,
    L_ANGLE,   // '<'
    L_ANGLE_SLASH, // "</"
    SLASH_R_ANGLE, // "/>"
    R_ANGLE,   // '>'
    L_ANGLE_BANG_DOCTYPE, // "<!DOCTYPE"
    L_BRACKET, // '['
    R_BRACKET, // ']'
    DOCTYPE_INNER, // raw bytes of an internal subset, opaque for this spike

    // Nodes.
    DOCUMENT,
    PROLOG,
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
    REPAIR, // wraps a recovered/healed span (lenient mode only)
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
        assert!(raw.0 <= REPAIR as u16);
        unsafe { std::mem::transmute::<u16, SyntaxKind>(raw.0) }
    }
    fn kind_to_raw(kind: SyntaxKind) -> rowan::SyntaxKind {
        kind.into()
    }
}

pub type SyntaxNode = rowan::SyntaxNode<Lang>;
#[allow(dead_code)]
pub type SyntaxToken = rowan::SyntaxToken<Lang>;
