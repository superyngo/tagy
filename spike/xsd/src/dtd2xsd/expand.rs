//! Parameter-entity macro expansion: the part of DTD processing that turns a
//! modular DTD (internal subset + an external subset spread across many
//! `xs:include`/`xs:import`-style files, stitched together with `%pe;`
//! references and `<![ INCLUDE|IGNORE [ ... ]]>` conditional sections) into
//! one flat stream of `<!ELEMENT>`/`<!ATTLIST>`/`<!NOTATION>` declarations,
//! with every parameter entity reference already substituted. The XML spec
//! requires this ("included as PE") for the external subset; general
//! entities (`&name;`) are not DTD-structural and are left untouched.
//!
//! First-wins semantics for entity (re)declaration: a `HashMap::entry(..)
//! .or_insert_with(..)` naturally implements it.

use super::util::{find_decl_end, is_name_token};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 200;

#[derive(Clone)]
enum PeValue {
    Literal(String),
    ExternalFile(PathBuf),
}

struct Ctx {
    param: HashMap<String, PeValue>,
    out: String,
    notes: Vec<String>,
}

fn read_file(path: &Path, notes: &mut Vec<String>) -> String {
    match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            notes.push(format!("could not read {}: {e} (treated as empty)", path.display()));
            String::new()
        }
    }
}

/// Plain macro text substitution: every `%name;` becomes its (recursively
/// expanded) replacement text. Used for a single declaration's body and for
/// a conditional section's keyword -- contexts where only text, never a new
/// top-level declaration boundary, is expected to appear.
fn expand_value(text: &str, ctx: &mut Ctx, depth: usize) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < text.len() {
        if text.as_bytes()[i] == b'%' {
            if let Some(end) = text[i + 1..].find(';') {
                let name = &text[i + 1..i + 1 + end];
                if is_name_token(name) {
                    i += 2 + end;
                    if depth >= MAX_DEPTH {
                        ctx.notes
                            .push(format!("parameter entity %{name}; nested too deep, stopped expanding"));
                        continue;
                    }
                    match ctx.param.get(name).cloned() {
                        Some(PeValue::Literal(v)) => out.push_str(&expand_value(&v, ctx, depth + 1)),
                        Some(PeValue::ExternalFile(p)) => {
                            let content = read_file(&p, &mut ctx.notes);
                            out.push_str(&expand_value(&content, ctx, depth + 1));
                        }
                        None => ctx
                            .notes
                            .push(format!("undefined parameter entity %{name}; (treated as empty)")),
                    }
                    continue;
                }
            }
        }
        let ch_len = text[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        out.push_str(&text[i..i + ch_len]);
        i += ch_len;
    }
    out
}

/// Index of the `]` that starts the closing `]]>` of a conditional section
/// whose content begins at `start` (i.e. one level of `<![...[` already
/// open), accounting for sections nested inside it.
fn find_matching_close(text: &str, start: usize) -> usize {
    let mut i = start;
    let mut depth = 1i32;
    while i < text.len() {
        if text[i..].starts_with("<![") {
            depth += 1;
            i += 3;
        } else if text[i..].starts_with("]]>") {
            depth -= 1;
            if depth == 0 {
                return i;
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    text.len()
}

fn parse_entity_value(rest: &str, base_dir: &Path, ctx: &mut Ctx) -> PeValue {
    let rest = rest.trim_start();
    if let Some(r) = rest.strip_prefix("SYSTEM") {
        let mut c = super::util::Cursor::new(r);
        let lit = c.parse_literal();
        PeValue::ExternalFile(base_dir.join(lit))
    } else if let Some(r) = rest.strip_prefix("PUBLIC") {
        let mut c = super::util::Cursor::new(r);
        let _pubid = c.parse_literal();
        c.skip_ws();
        if matches!(c.peek(), Some('"' | '\'')) {
            let sysid = c.parse_literal();
            PeValue::ExternalFile(base_dir.join(sysid))
        } else {
            ctx.notes.push("PUBLIC entity with no system literal, ignored".into());
            PeValue::Literal(String::new())
        }
    } else {
        let mut c = super::util::Cursor::new(rest);
        PeValue::Literal(c.parse_literal())
    }
}

fn parse_entity_decl(raw: &str, base_dir: &Path, ctx: &mut Ctx) {
    let raw = raw.trim_start();
    let (is_param, rest) = match raw.strip_prefix('%') {
        Some(r) => (true, r.trim_start()),
        None => (false, raw),
    };
    let mut c = super::util::Cursor::new(rest);
    let name = c.parse_name();
    if name.is_empty() {
        return;
    }
    if !is_param {
        return; // general entities: structural no-op for DTD->XSD, see module doc.
    }
    let value = parse_entity_value(&rest[c.pos..], base_dir, ctx);
    ctx.param.entry(name).or_insert(value);
}

fn drive(text: &str, base_dir: &Path, ctx: &mut Ctx, depth: usize) {
    if depth >= MAX_DEPTH {
        ctx.notes.push("DTD nesting too deep, stopped scanning".into());
        return;
    }
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if rest.starts_with("<!--") {
            i += rest.find("-->").map(|e| e + 3).unwrap_or(rest.len());
        } else if rest.starts_with("<?") {
            i += rest.find("?>").map(|e| e + 2).unwrap_or(rest.len());
        } else if rest.starts_with("<![") {
            let kw_start = i + 3;
            let Some(bracket_rel) = text[kw_start..].find('[') else {
                break;
            };
            let bracket = kw_start + bracket_rel;
            let keyword = expand_value(text[kw_start..bracket].trim(), ctx, depth + 1);
            let content_start = bracket + 1;
            let close_at = find_matching_close(text, content_start);
            let inner = &text[content_start..close_at];
            match keyword.trim() {
                "INCLUDE" => drive(inner, base_dir, ctx, depth + 1),
                "IGNORE" => {}
                other => ctx
                    .notes
                    .push(format!("conditional section keyword {other:?} is neither INCLUDE nor IGNORE, ignored")),
            }
            i = (close_at + 3).min(text.len());
        } else if rest.starts_with("<!ENTITY") {
            let decl_start = i + "<!ENTITY".len();
            let end = find_decl_end(text, decl_start);
            parse_entity_decl(&text[decl_start..end.saturating_sub(1).max(decl_start)], base_dir, ctx);
            i = end;
        } else if rest.starts_with("<!ELEMENT") || rest.starts_with("<!ATTLIST") || rest.starts_with("<!NOTATION") {
            let kw_len = if rest.starts_with("<!ELEMENT") {
                "<!ELEMENT".len()
            } else if rest.starts_with("<!ATTLIST") {
                "<!ATTLIST".len()
            } else {
                "<!NOTATION".len()
            };
            let tag = &rest[2..kw_len];
            let decl_start = i + kw_len;
            let end = find_decl_end(text, decl_start);
            let raw_body = &text[decl_start..end.saturating_sub(1).max(decl_start)];
            let body = expand_value(raw_body, ctx, depth + 1);
            ctx.out.push_str("<!");
            ctx.out.push_str(tag);
            ctx.out.push_str(&body);
            ctx.out.push_str(">\n");
            i = end;
        } else if rest.starts_with('%') {
            match rest.find(';') {
                Some(semi) if is_name_token(&rest[1..semi]) => {
                    let name = rest[1..semi].to_string();
                    i += 1 + name.len() + 1;
                    if depth >= MAX_DEPTH {
                        ctx.notes.push(format!("parameter entity %{name}; nested too deep, stopped"));
                        continue;
                    }
                    match ctx.param.get(&name).cloned() {
                        Some(PeValue::Literal(v)) => drive(&v, base_dir, ctx, depth + 1),
                        Some(PeValue::ExternalFile(p)) => {
                            let content = read_file(&p, &mut ctx.notes);
                            let parent = p.parent().unwrap_or(base_dir).to_path_buf();
                            drive(&content, &parent, ctx, depth + 1);
                        }
                        None => ctx
                            .notes
                            .push(format!("undefined parameter entity %{name}; between declarations (ignored)")),
                    }
                }
                _ => i += 1,
            }
        } else {
            let ch_len = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            i += ch_len;
        }
    }
}

/// Expands an internal subset (if any) followed by the external DTD rooted
/// at `entry_path`, sharing one entity table (so an internal-subset
/// parameter entity declared first wins over the external one of the same
/// name -- exactly how a real customization layer overrides a module).
/// Returns the flat `<!ELEMENT>`/`<!ATTLIST>`/`<!NOTATION>` stream and any
/// notes recorded along the way (undefined entities, unreadable files, ...).
pub fn expand_dtd(entry_path: &Path, internal_subset: Option<&str>) -> (String, Vec<String>) {
    let mut ctx = Ctx {
        param: HashMap::new(),
        out: String::new(),
        notes: Vec::new(),
    };
    let base_dir = entry_path.parent().unwrap_or(Path::new(".")).to_path_buf();
    if let Some(internal) = internal_subset {
        drive(internal, &base_dir, &mut ctx, 0);
    }
    let content = read_file(entry_path, &mut ctx.notes);
    drive(&content, &base_dir, &mut ctx, 0);
    (ctx.out, ctx.notes)
}
