//! Data model for a merged, fully macro-expanded DTD: just enough of the XML
//! 1.0 DTD grammar to represent what XHTML 1.0 Strict and DocBook 4.5 use.

/// An insertion-order-preserving map with "first write wins" semantics,
/// matching the XML spec's rule that the first declaration of a given name
/// is binding and later ones are ignored.
pub struct FirstWinsMap<V> {
    order: Vec<String>,
    values: std::collections::HashMap<String, V>,
}

impl<V> Default for FirstWinsMap<V> {
    fn default() -> Self {
        FirstWinsMap { order: Vec::new(), values: std::collections::HashMap::new() }
    }
}

impl<V> FirstWinsMap<V> {
    pub fn insert_if_absent(&mut self, key: &str, make: impl FnOnce() -> V) {
        if !self.values.contains_key(key) {
            self.order.push(key.to_string());
            self.values.insert(key.to_string(), make());
        }
    }

    pub fn get_mut_or_insert(&mut self, key: &str, make: impl FnOnce() -> V) -> &mut V {
        if !self.values.contains_key(key) {
            self.order.push(key.to_string());
            self.values.insert(key.to_string(), make());
        }
        self.values.get_mut(key).unwrap()
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        self.values.get(key)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.order.iter().map(|k| (k.as_str(), self.values.get(k).unwrap()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occ {
    One,
    Opt,
    Star,
    Plus,
}

impl Occ {
    pub fn min_occurs(self) -> &'static str {
        match self {
            Occ::One | Occ::Plus => "1",
            Occ::Opt | Occ::Star => "0",
        }
    }

    pub fn max_occurs(self) -> &'static str {
        match self {
            Occ::One | Occ::Opt => "1",
            Occ::Star | Occ::Plus => "unbounded",
        }
    }
}

pub enum CpKind {
    Name(String),
    Seq(Vec<Cp>),
    Choice(Vec<Cp>),
}

pub struct Cp {
    pub kind: CpKind,
    pub occ: Occ,
}

pub enum Content {
    Empty,
    Any,
    /// `(#PCDATA)` (empty vec) or `(#PCDATA|a|b)*`.
    Mixed(Vec<String>),
    Children(Cp),
}

pub enum AttType {
    Cdata,
    Id,
    IdRef,
    IdRefs,
    Entity,
    Entities,
    NmToken,
    NmTokens,
    /// Enumeration `(a|b|c)`; approximated in XSD as `xs:NMTOKEN` +
    /// `xs:enumeration` facets, same as `Notation` below.
    Enumeration(Vec<String>),
    /// `NOTATION (a|b|c)`; XSD has no attribute type that both restricts to
    /// a name list *and* requires those names be declared notations, so this
    /// is approximated the same way as `Enumeration` (see xsd_gen's notes).
    Notation(Vec<String>),
}

pub enum AttDefault {
    Required,
    Implied,
    Fixed(String),
    Default(String),
}

pub struct AttDef {
    pub att_type: AttType,
    pub default: AttDefault,
}

pub struct Notation {
    pub public_id: Option<String>,
    pub system_id: Option<String>,
}

#[derive(Default)]
pub struct Dtd {
    pub elements: FirstWinsMap<Content>,
    /// element name -> (attribute name -> def), attribute defs first-wins
    /// per attribute, accumulated across every `<!ATTLIST>` for that element
    /// (the XML spec allows more than one `<!ATTLIST>` per element).
    pub attlists: FirstWinsMap<FirstWinsMap<AttDef>>,
    pub notations: FirstWinsMap<Notation>,
    /// Free-text notes about anything skipped or approximated, collected as
    /// they are actually encountered (not a hypothetical list).
    pub notes: Vec<String>,
}
