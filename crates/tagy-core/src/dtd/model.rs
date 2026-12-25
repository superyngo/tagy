//! What a DTD declares, with every name as a number.

use super::order::Order;
use std::collections::{HashMap, HashSet};

/// The number of a name, of an Element or an Attribute, in its `Dtd`.
pub(crate) type Name = u32;

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Dtd {
    names: HashMap<Box<str>, Name>,
    /// By `Name`. One that is not declared, or no Element, has no `content`.
    pub elements: Vec<Element>,
    /// The entities whose content is only text, by name.
    pub texts: HashSet<Box<str>>,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Element {
    pub content: Option<Content>,
    /// For a `Content::Children`.
    pub order: Option<Order>,
    /// By name.
    pub attributes: Vec<Attribute>,
    /// The places in `attributes` of those that must be there.
    pub required: Vec<usize>,
}

impl Element {
    pub fn attribute(&self, name: Name) -> Option<&Attribute> {
        let at = self.attributes.binary_search_by_key(&name, |a| a.name);
        Some(&self.attributes[at.ok()?])
    }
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
    pub name: Name,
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
    /// The number of a name, if the DTD has it anywhere.
    pub fn number_of(&self, name: &str) -> Option<Name> {
        self.names.get(name).copied()
    }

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

    /// By number.
    pub fn names(&self) -> Vec<&str> {
        let mut names = vec![""; self.names.len()];
        for (name, &number) in &self.names {
            names[number as usize] = name;
        }
        names
    }
}
