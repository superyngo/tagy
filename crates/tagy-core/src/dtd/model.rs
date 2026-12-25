//! What a DTD declares, with every name as a number.

use std::collections::HashMap;

/// The number of an Element's name in its `Dtd`.
pub(crate) type Name = u32;

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Dtd {
    names: HashMap<Box<str>, Name>,
    /// By `Name`. One that is only named elsewhere has no `content`.
    pub elements: Vec<Element>,
    /// The entities whose content is only text, by name.
    pub texts: Vec<Box<str>>,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Element {
    pub content: Option<Content>,
    pub attributes: Vec<Attribute>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Content {
    Empty,
    Any,
    /// Text, and these in any order.
    Mixed(Vec<Name>),
    Children(Particle),
}

#[derive(Debug, PartialEq)]
pub(crate) struct Particle {
    pub kind: ParticleKind,
    pub occurs: Occurs,
}

#[derive(Debug, PartialEq)]
pub(crate) enum ParticleKind {
    Name(Name),
    Sequence(Vec<Particle>),
    Choice(Vec<Particle>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Occurs {
    Once,
    /// `?`
    Optional,
    /// `*`
    Any,
    /// `+`
    Some,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Attribute {
    pub name: Box<str>,
    pub kind: AttributeKind,
    pub default: AttributeDefault,
}

#[derive(Debug, PartialEq)]
pub(crate) enum AttributeKind {
    /// CDATA
    Text,
    Id,
    IdRef,
    IdRefs,
    /// ENTITY
    Name,
    /// ENTITIES
    Names,
    /// NMTOKEN
    Token,
    /// NMTOKENS
    Tokens,
    /// A list of values, or of notations.
    OneOf(Vec<Box<str>>),
}

#[derive(Debug, PartialEq)]
pub(crate) enum AttributeDefault {
    Required,
    Implied,
    Fixed(Box<str>),
    Value,
}

impl Dtd {
    /// The number of a name, a new one when it has none.
    pub fn number(&mut self, name: &str) -> Name {
        if let Some(&number) = self.names.get(name) {
            return number;
        }
        let number = self.elements.len() as Name;
        self.names.insert(name.into(), number);
        self.elements.push(Element::default());
        number
    }

    #[cfg(test)]
    pub fn each_name(&self, mut done: impl FnMut(&str)) {
        let mut names: Vec<_> = self.names.iter().collect();
        names.sort_by_key(|(_, &number)| number);
        names.into_iter().for_each(|(name, _)| done(name));
    }
}
