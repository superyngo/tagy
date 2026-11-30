//! Translates a merged `Dtd` into an XSD document string. Every DTD element
//! name gets one global `xs:element` + one named `xs:complexType`; content
//! models reference other elements by `ref=` (proven to resolve correctly
//! across a multi-file schema by step 7's `xsd-schema` harness -- here there
//! is only ever one flat output file, since the DTD's own modularity was
//! already resolved away by `expand.rs`).

use super::model::{AttDef, AttDefault, AttType, Content, Cp, CpKind, Dtd};
use super::util::xml_escape;
use std::fmt::Write as _;

fn write_particle(cp: &Cp, out: &mut String) {
    match &cp.kind {
        CpKind::Name(n) => {
            let _ = write!(
                out,
                "<xs:element ref=\"{}\" minOccurs=\"{}\" maxOccurs=\"{}\"/>",
                xml_escape(n),
                cp.occ.min_occurs(),
                cp.occ.max_occurs()
            );
        }
        CpKind::Seq(members) => {
            let _ = write!(
                out,
                "<xs:sequence minOccurs=\"{}\" maxOccurs=\"{}\">",
                cp.occ.min_occurs(),
                cp.occ.max_occurs()
            );
            for m in members {
                write_particle(m, out);
            }
            out.push_str("</xs:sequence>");
        }
        CpKind::Choice(members) => {
            let _ = write!(
                out,
                "<xs:choice minOccurs=\"{}\" maxOccurs=\"{}\">",
                cp.occ.min_occurs(),
                cp.occ.max_occurs()
            );
            for m in members {
                write_particle(m, out);
            }
            out.push_str("</xs:choice>");
        }
    }
}

fn write_attr(
    name: &str,
    def: &AttDef,
    out: &mut String,
    notes: &mut Vec<String>,
    colon_note_added: &mut bool,
    xmlns_note_added: &mut bool,
) {
    let (use_, default_attr) = match &def.default {
        AttDefault::Required => ("required", String::new()),
        AttDefault::Implied => ("optional", String::new()),
        AttDefault::Fixed(v) => ("optional", format!(" fixed=\"{}\"", xml_escape(v))),
        AttDefault::Default(v) => ("optional", format!(" default=\"{}\"", xml_escape(v))),
    };
    // DTDs are namespace-oblivious, so `xmlns="..."` (a fixed attribute on
    // `html` in the XHTML DTDs) is declared as if it were an ordinary
    // attribute; XSD forbids an attribute literally named `xmlns` (it is
    // always a namespace declaration, never a regular attribute), so it is
    // dropped. This also means a sample document validated against a
    // DTD-translated schema must *not* actually declare that namespace
    // (doing so would move every element into it, away from the
    // translated schema's no-namespace declarations).
    if name == "xmlns" || name.starts_with("xmlns:") {
        if !*xmlns_note_added {
            notes.push(
                "attribute(s) named xmlns/xmlns:* dropped (XSD forbids declaring them; DTDs have \
                 no namespace concept, so this also means instances validated against a \
                 DTD-translated schema must stay unprefixed/unnamespaced)"
                    .to_string(),
            );
            *xmlns_note_added = true;
        }
        return;
    }
    // XSD's `name=` must be an NCName (no colon); DTDs are colon-oblivious
    // and happily declare attributes like `xml:lang` as a plain name. The
    // `xml:` prefix is the one namespace prefix the XML spec reserves and
    // every XSD processor recognizes without an explicit import, so those
    // become `ref="xml:...` instead; anything else with a colon (not seen
    // in XHTML 1.0 Strict or DocBook 4.5) is reported and its colon
    // replaced so the schema still loads.
    if let Some(local) = name.strip_prefix("xml:") {
        let _ = write!(out, "<xs:attribute ref=\"xml:{}\" use=\"{}\"{}/>", xml_escape(local), use_, default_attr);
        return;
    }
    let name = if name.contains(':') {
        if !*colon_note_added {
            notes.push(format!(
                "attribute name {name:?} contains ':' other than the reserved xml: prefix; translated with the colon replaced by '_'"
            ));
            *colon_note_added = true;
        }
        name.replace(':', "_")
    } else {
        name.to_string()
    };
    let name = name.as_str();
    let builtin = match def.att_type {
        AttType::Cdata => Some("xs:string"),
        AttType::Id => Some("xs:ID"),
        AttType::IdRef => Some("xs:IDREF"),
        AttType::IdRefs => Some("xs:IDREFS"),
        AttType::Entity => Some("xs:ENTITY"),
        AttType::Entities => Some("xs:ENTITIES"),
        AttType::NmToken => Some("xs:NMTOKEN"),
        AttType::NmTokens => Some("xs:NMTOKENS"),
        AttType::Enumeration(_) | AttType::Notation(_) => None,
    };
    match builtin {
        Some(ty) => {
            let _ = write!(
                out,
                "<xs:attribute name=\"{}\" type=\"{}\" use=\"{}\"{}/>",
                xml_escape(name),
                ty,
                use_,
                default_attr
            );
        }
        None => {
            let vals = match &def.att_type {
                AttType::Enumeration(v) | AttType::Notation(v) => v,
                _ => unreachable!(),
            };
            let _ = write!(
                out,
                "<xs:attribute name=\"{}\" use=\"{}\"{}>",
                xml_escape(name),
                use_,
                default_attr
            );
            out.push_str("<xs:simpleType><xs:restriction base=\"xs:NMTOKEN\">");
            for v in vals {
                let _ = write!(out, "<xs:enumeration value=\"{}\"/>", xml_escape(v));
            }
            out.push_str("</xs:restriction></xs:simpleType></xs:attribute>");
        }
    }
}

pub fn generate(dtd: &Dtd) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut notes = dtd.notes.clone();
    let mut notation_attr_note_added = false;
    let mut colon_note_added = false;
    let mut xmlns_note_added = false;

    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(
        "<xs:schema xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" \
         xmlns:xml=\"http://www.w3.org/XML/1998/namespace\">\n",
    );
    out.push_str("<xs:import namespace=\"http://www.w3.org/XML/1998/namespace\"/>\n");

    for (name, notation) in dtd.notations.iter() {
        match (&notation.public_id, &notation.system_id) {
            (None, None) => notes.push(format!("notation {name} has neither PUBLIC nor SYSTEM id, skipped")),
            (public, system) => {
                let _ = write!(out, "<xs:notation name=\"{}\"", xml_escape(name));
                if let Some(p) = public {
                    let _ = write!(out, " public=\"{}\"", xml_escape(p));
                }
                if let Some(s) = system {
                    let _ = write!(out, " system=\"{}\"", xml_escape(s));
                }
                out.push_str("/>\n");
            }
        }
    }

    for (name, content) in dtd.elements.iter() {
        let attrs = dtd.attlists.get(name);
        let has_attrs = attrs.map(|m| m.iter().next().is_some()).unwrap_or(false);

        if let Content::Mixed(children) = content {
            if children.is_empty() && !has_attrs {
                let _ = writeln!(out, "<xs:element name=\"{}\" type=\"xs:string\"/>", xml_escape(name));
                continue;
            }
        }

        let type_name = format!("{name}.type");
        let _ = writeln!(
            out,
            "<xs:element name=\"{}\" type=\"{}\"/>",
            xml_escape(name),
            xml_escape(&type_name)
        );
        let _ = write!(out, "<xs:complexType name=\"{}\"", xml_escape(&type_name));

        let mixed = matches!(content, Content::Any | Content::Mixed(_));
        if mixed {
            out.push_str(" mixed=\"true\"");
        }

        let needs_body = !matches!(content, Content::Empty) || has_attrs;
        if !needs_body {
            out.push_str("/>\n");
            continue;
        }
        out.push_str(">\n");
        match content {
            Content::Empty => {}
            Content::Any => {
                out.push_str("<xs:sequence><xs:any processContents=\"skip\" minOccurs=\"0\" maxOccurs=\"unbounded\"/></xs:sequence>\n");
            }
            Content::Mixed(children) => {
                if !children.is_empty() {
                    out.push_str("<xs:choice minOccurs=\"0\" maxOccurs=\"unbounded\">\n");
                    for child in children {
                        let _ = writeln!(out, "<xs:element ref=\"{}\"/>", xml_escape(child));
                    }
                    out.push_str("</xs:choice>\n");
                }
            }
            Content::Children(cp) => {
                match &cp.kind {
                    CpKind::Name(_) => {
                        out.push_str("<xs:sequence>");
                        write_particle(cp, &mut out);
                        out.push_str("</xs:sequence>\n");
                    }
                    _ => {
                        write_particle(cp, &mut out);
                        out.push('\n');
                    }
                }
            }
        }
        if let Some(attrs) = attrs {
            for (attname, def) in attrs.iter() {
                if matches!(def.att_type, AttType::Notation(_)) && !notation_attr_note_added {
                    notes.push(
                        "attribute type NOTATION(...) approximated as an xs:NMTOKEN enumeration \
                         (XSD's own xs:NOTATION also requires the names be declared xs:notation \
                         components, which this translator does not cross-check)"
                            .to_string(),
                    );
                    notation_attr_note_added = true;
                }
                write_attr(attname, def, &mut out, &mut notes, &mut colon_note_added, &mut xmlns_note_added);
                out.push('\n');
            }
        }
        out.push_str("</xs:complexType>\n");
    }

    out.push_str("</xs:schema>\n");
    (out, notes)
}
