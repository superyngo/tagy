//! Structural parser: turns the flat, fully macro-expanded declaration
//! stream from `expand.rs` into a `Dtd` (model.rs). No more parameter
//! entities or conditional sections exist at this point -- just ordinary
//! `<!ELEMENT>`, `<!ATTLIST>`, `<!NOTATION>` grammar.

use super::model::{AttDef, AttDefault, AttType, Content, Cp, CpKind, Dtd, FirstWinsMap, Notation, Occ};
use super::util::{find_decl_end, Cursor};

fn parse_occ(c: &mut Cursor) -> Occ {
    match c.peek() {
        Some('?') => {
            c.pos += 1;
            Occ::Opt
        }
        Some('*') => {
            c.pos += 1;
            Occ::Star
        }
        Some('+') => {
            c.pos += 1;
            Occ::Plus
        }
        _ => Occ::One,
    }
}

fn parse_cp(c: &mut Cursor) -> Cp {
    c.skip_ws();
    let kind = if c.eat('(') {
        group_inner(c)
    } else {
        CpKind::Name(c.parse_name())
    };
    let occ = parse_occ(c);
    Cp { kind, occ }
}

fn group_inner(c: &mut Cursor) -> CpKind {
    // '(' already consumed.
    let mut members = vec![parse_cp(c)];
    let mut is_choice = false;
    loop {
        c.skip_ws();
        if c.eat('|') {
            is_choice = true;
            members.push(parse_cp(c));
        } else if c.eat(',') {
            members.push(parse_cp(c));
        } else {
            break;
        }
    }
    c.skip_ws();
    c.eat(')');
    if is_choice {
        CpKind::Choice(members)
    } else {
        CpKind::Seq(members)
    }
}

/// `body` is everything after the element name in an `<!ELEMENT name ...>`
/// declaration.
pub fn parse_content(body: &str) -> Content {
    let trimmed = body.trim();
    if trimmed == "EMPTY" {
        return Content::Empty;
    }
    if trimmed == "ANY" {
        return Content::Any;
    }
    let Some(paren) = body.find('(') else {
        return Content::Empty; // malformed; nothing sensible to do
    };
    let mut c = Cursor::new(body);
    c.pos = paren;
    c.eat('(');
    if c.s[c.pos..].trim_start().starts_with("#PCDATA") {
        c.skip_ws();
        c.pos += "#PCDATA".len();
        let mut names = Vec::new();
        loop {
            c.skip_ws();
            if c.eat('|') {
                c.skip_ws();
                names.push(c.parse_name());
            } else {
                break;
            }
        }
        c.skip_ws();
        c.eat(')');
        c.eat('*');
        return Content::Mixed(names);
    }
    let kind = group_inner(&mut c);
    let occ = parse_occ(&mut c);
    Content::Children(Cp { kind, occ })
}

fn parse_name_list_group(c: &mut Cursor) -> Vec<String> {
    c.eat('(');
    let mut v = Vec::new();
    loop {
        c.skip_ws();
        v.push(c.parse_name());
        c.skip_ws();
        if !c.eat('|') {
            break;
        }
    }
    c.skip_ws();
    c.eat(')');
    v
}

fn parse_att_type(c: &mut Cursor) -> AttType {
    if c.try_consume_keyword("CDATA") {
        AttType::Cdata
    } else if c.try_consume_keyword("IDREFS") {
        AttType::IdRefs
    } else if c.try_consume_keyword("IDREF") {
        AttType::IdRef
    } else if c.try_consume_keyword("ID") {
        AttType::Id
    } else if c.try_consume_keyword("ENTITIES") {
        AttType::Entities
    } else if c.try_consume_keyword("ENTITY") {
        AttType::Entity
    } else if c.try_consume_keyword("NMTOKENS") {
        AttType::NmTokens
    } else if c.try_consume_keyword("NMTOKEN") {
        AttType::NmToken
    } else if c.try_consume_keyword("NOTATION") {
        c.skip_ws();
        AttType::Notation(parse_name_list_group(c))
    } else {
        AttType::Enumeration(parse_name_list_group(c))
    }
}

fn parse_att_default(c: &mut Cursor) -> AttDefault {
    if c.try_consume_keyword("#REQUIRED") {
        AttDefault::Required
    } else if c.try_consume_keyword("#IMPLIED") {
        AttDefault::Implied
    } else if c.try_consume_keyword("#FIXED") {
        c.skip_ws();
        AttDefault::Fixed(c.parse_literal())
    } else {
        AttDefault::Default(c.parse_literal())
    }
}

/// `body` is the whole `<!ATTLIST ...>` content: `element (name type
/// default)*`.
pub fn parse_attlist(body: &str) -> (String, Vec<(String, AttDef)>) {
    let mut c = Cursor::new(body);
    let elem = c.parse_name();
    let mut defs = Vec::new();
    loop {
        c.skip_ws();
        if c.at_end() {
            break;
        }
        let attname = c.parse_name();
        if attname.is_empty() {
            break;
        }
        c.skip_ws();
        let att_type = parse_att_type(&mut c);
        c.skip_ws();
        let default = parse_att_default(&mut c);
        defs.push((attname, AttDef { att_type, default }));
    }
    (elem, defs)
}

/// `body` is the whole `<!NOTATION ...>` content.
pub fn parse_notation(body: &str) -> (String, Notation) {
    let mut c = Cursor::new(body);
    let name = c.parse_name();
    c.skip_ws();
    let (public_id, system_id) = if c.try_consume_keyword("PUBLIC") {
        c.skip_ws();
        let pubid = c.parse_literal();
        c.skip_ws();
        let sysid = matches!(c.peek(), Some('"' | '\'')).then(|| c.parse_literal());
        (Some(pubid), sysid)
    } else if c.try_consume_keyword("SYSTEM") {
        c.skip_ws();
        (None, Some(c.parse_literal()))
    } else {
        (None, None)
    };
    (name, Notation { public_id, system_id })
}

pub fn parse_dtd(flat: &str) -> Dtd {
    let mut dtd = Dtd::default();
    let mut i = 0;
    while i < flat.len() {
        let rest = &flat[i..];
        let tag_len = if rest.starts_with("<!ELEMENT") {
            Some("<!ELEMENT".len())
        } else if rest.starts_with("<!ATTLIST") {
            Some("<!ATTLIST".len())
        } else if rest.starts_with("<!NOTATION") {
            Some("<!NOTATION".len())
        } else {
            None
        };
        let Some(tag_len) = tag_len else {
            i += 1;
            continue;
        };
        let tag = &rest[2..tag_len];
        let decl_start = i + tag_len;
        let end = find_decl_end(flat, decl_start);
        let body_end = end.saturating_sub(1).max(decl_start);
        let body = &flat[decl_start..body_end];
        match tag {
            "ELEMENT" => {
                let mut c = Cursor::new(body);
                let name = c.parse_name();
                let content = parse_content(&body[c.pos..]);
                if !name.is_empty() {
                    dtd.elements.insert_if_absent(&name, || content);
                }
            }
            "ATTLIST" => {
                let (elem, defs) = parse_attlist(body);
                if !elem.is_empty() {
                    let map = dtd.attlists.get_mut_or_insert(&elem, FirstWinsMap::default);
                    for (attname, def) in defs {
                        map.insert_if_absent(&attname, || def);
                    }
                }
            }
            "NOTATION" => {
                let (name, notation) = parse_notation(body);
                if !name.is_empty() {
                    dtd.notations.insert_if_absent(&name, || notation);
                }
            }
            _ => unreachable!(),
        }
        i = end;
    }
    dtd
}
