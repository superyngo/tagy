//! O4 spike step 3: HTML profile. Measures the html5lib-tests tree-construction
//! corpus for (a) byte-identical round trip of our lossless CST (hard
//! acceptance item) and (b) an approximate comparison against the corpus's
//! expected `#document` dumps (informational diff count, reviewed by hand;
//! the O4 plan does not require this to be zero). Throwaway; see
//! docs/plan/2026-11-30-o4-spike.md.

use html5gum::emitters::default::Token;
use html5gum::Tokenizer;
use spike_parse::html::{parse, HtmlSyntaxNode};
use std::fs;
use std::path::Path;

struct Case {
    data: String,
    expected_document: Option<String>,
    is_fragment: bool,
}

fn parse_dat(content: &str) -> Vec<Case> {
    let mut cases = Vec::new();
    let mut section = "";
    let mut data_lines: Vec<&str> = Vec::new();
    let mut doc_lines: Vec<&str> = Vec::new();
    let mut is_fragment = false;
    let mut have_case = false;

    macro_rules! flush {
        () => {
            if have_case {
                cases.push(Case {
                    data: data_lines.join("\n"),
                    expected_document: if doc_lines.is_empty() {
                        None
                    } else {
                        Some(doc_lines.join("\n"))
                    },
                    is_fragment,
                });
            }
            data_lines.clear();
            doc_lines.clear();
            is_fragment = false;
            have_case = false;
        };
    }

    for line in content.lines() {
        match line {
            "#data" => {
                flush!();
                have_case = true;
                section = "data";
            }
            "#errors" | "#new-errors" | "#script-on" | "#script-off" => section = "ignore",
            "#document-fragment" => {
                is_fragment = true;
                section = "ignore";
            }
            "#document" => section = "document",
            _ => match section {
                "data" => data_lines.push(line),
                "document" => doc_lines.push(line),
                _ => {}
            },
        }
    }
    flush!();
    cases
}

// --- Approximate expected-tree dump, for informational comparison only. ---
// Synthesizes the implicit <html>/<head>/<body> that real HTML5 tree
// construction adds, since almost every corpus input omits them; everything
// past that (auto-closing on <p><p>, adoption agency, foster parenting,
// foreign content, select/table insertion modes, ...) is NOT replicated, by
// design (see spike_parse::html module docs) — diffs from those are expected.

#[derive(Debug)]
enum DTok {
    Start {
        name: String,
        attrs: Vec<(String, String)>,
    },
    End {
        name: String,
    },
    Text(String),
    Comment(String),
    Doctype {
        name: String,
        public: Option<String>,
        system: Option<String>,
    },
}

fn tokenize_decoded(src: &str) -> Vec<DTok> {
    let mut emitter = html5gum::emitters::default::DefaultEmitter::default();
    emitter.naively_switch_states(true);
    let mut out = Vec::new();
    for r in Tokenizer::new_with_emitter(src, emitter) {
        let Ok(tok) = r;
        match tok {
            Token::StartTag(t) => {
                let mut attrs: Vec<(String, String)> = t
                    .attributes
                    .iter()
                    .map(|(k, v)| {
                        (
                            String::from_utf8_lossy(k).to_string(),
                            String::from_utf8_lossy(&v.value).to_string(),
                        )
                    })
                    .collect();
                attrs.sort();
                out.push(DTok::Start {
                    name: String::from_utf8_lossy(&t.name).to_lowercase(),
                    attrs,
                });
            }
            Token::EndTag(t) => out.push(DTok::End {
                name: String::from_utf8_lossy(&t.name).to_lowercase(),
            }),
            Token::String(t) => out.push(DTok::Text(String::from_utf8_lossy(&t.value).to_string())),
            Token::Comment(t) => out.push(DTok::Comment(String::from_utf8_lossy(&t.value).to_string())),
            Token::Doctype(t) => out.push(DTok::Doctype {
                name: String::from_utf8_lossy(&t.name).to_lowercase(),
                public: t.public_identifier.map(|s| String::from_utf8_lossy(&s).to_string()),
                system: t.system_identifier.map(|s| String::from_utf8_lossy(&s).to_string()),
            }),
            Token::ProcessingInstruction(_) | Token::Error(_) => {}
        }
    }
    out
}

const HEAD_ELEMS: &[&str] = &[
    "base", "basefont", "bgsound", "link", "meta", "noframes", "script", "style", "template",
    "title",
];
const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

fn is_ws(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_whitespace())
}

fn dump(tokens: &[DTok]) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut i = 0usize;
    let n = tokens.len();

    // Leading doctype / comments / whitespace, before <html>.
    while i < n {
        match &tokens[i] {
            DTok::Doctype { name, public, system } => {
                if public.is_none() && system.is_none() {
                    lines.push(format!("| <!DOCTYPE {name}>"));
                } else {
                    lines.push(format!(
                        "| <!DOCTYPE {} \"{}\" \"{}\">",
                        name,
                        public.clone().unwrap_or_default(),
                        system.clone().unwrap_or_default()
                    ));
                }
                i += 1;
            }
            DTok::Comment(c) => {
                lines.push(format!("| <!-- {c} -->"));
                i += 1;
            }
            DTok::Text(t) if is_ws(t) => {
                i += 1;
            }
            _ => break,
        }
    }

    // <html>: real if literally present next, else synthesized.
    lines.push("| <html>".to_string());
    if i < n {
        if let DTok::Start { name, attrs } = &tokens[i] {
            if name == "html" {
                for (k, v) in attrs {
                    lines.push(format!("|   {k}=\"{v}\""));
                }
                i += 1;
            }
        }
    }

    // <head>: real if literally present next, else synthesized; stays open
    // while head-eligible tokens continue, generic one-level nesting for each
    // head child (title/script/style text content etc.).
    let head_was_real = matches!(&tokens.get(i), Some(DTok::Start{name,..}) if name == "head");
    if head_was_real {
        i += 1;
    }
    lines.push("|   <head>".to_string());
    loop {
        if i >= n {
            break;
        }
        match &tokens[i] {
            DTok::End { name } if name == "head" && head_was_real => {
                i += 1;
                break;
            }
            DTok::Comment(c) => {
                lines.push(format!("|     <!-- {c} -->"));
                i += 1;
            }
            DTok::Text(t) if is_ws(t) => {
                i += 1;
            }
            DTok::Start { name, attrs } if HEAD_ELEMS.contains(&name.as_str()) => {
                lines.push(format!("|     <{name}>"));
                for (k, v) in attrs {
                    lines.push(format!("|       {k}=\"{v}\""));
                }
                i += 1;
                if !VOID_ELEMENTS.contains(&name.as_str()) {
                    // Collect until the matching end tag (flat; head children
                    // don't nest further elements in this simplified model).
                    while i < n {
                        match &tokens[i] {
                            DTok::End { name: en } if en == name => {
                                i += 1;
                                break;
                            }
                            DTok::Text(t) => {
                                lines.push(format!("|       \"{t}\""));
                                i += 1;
                            }
                            _ => break,
                        }
                    }
                }
            }
            _ => break, // anything else ends head (not consumed; reprocessed in body)
        }
    }

    // <body>: real if literally present next, else synthesized.
    if matches!(&tokens.get(i), Some(DTok::Start{name,..}) if name == "body") {
        if let DTok::Start { attrs, .. } = &tokens[i] {
            lines.push("|   <body>".to_string());
            for (k, v) in attrs {
                lines.push(format!("|     {k}=\"{v}\""));
            }
        }
        i += 1;
    } else {
        lines.push("|   <body>".to_string());
    }

    // Generic stack-matched nesting for the rest (mirrors html.rs's
    // simplified, non-insertion-mode element matching).
    let mut stack: Vec<String> = vec!["body".to_string()]; // depth = stack.len() + 1
    while i < n {
        match &tokens[i] {
            DTok::Start { name, attrs } => {
                let depth = stack.len() + 1;
                lines.push(format!("| {}<{}>", "  ".repeat(depth), name));
                for (k, v) in attrs {
                    lines.push(format!("| {}{}=\"{}\"", "  ".repeat(depth + 1), k, v));
                }
                if !VOID_ELEMENTS.contains(&name.as_str()) {
                    stack.push(name.clone());
                }
            }
            DTok::End { name } => {
                if name == "body" || name == "html" {
                    // Ignored here (approximation of "after body"/"after
                    // html" mode): real parsing keeps routing most content
                    // back into body; we do too, by simply not popping.
                } else if let Some(pos) = stack.iter().rposition(|f| f == name) {
                    stack.truncate(pos.max(1)); // never pop the synthetic "body" frame
                }
            }
            DTok::Text(t) => {
                let depth = stack.len() + 1;
                lines.push(format!("| {}\"{}\"", "  ".repeat(depth), t));
            }
            DTok::Comment(c) => {
                let depth = stack.len() + 1;
                lines.push(format!("| {}<!-- {} -->", "  ".repeat(depth), c));
            }
            DTok::Doctype { .. } => {}
        }
        i += 1;
    }

    lines.join("\n")
}

fn main() {
    let dir = Path::new("../corpus/html/tree-construction");
    let mut files: Vec<_> = fs::read_dir(dir)
        .expect("read corpus dir")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|e| e == "dat").unwrap_or(false))
        .collect();
    files.sort();

    let mut total = 0u32;
    let mut fragments_skipped = 0u32;
    let mut round_trip_ok = 0u32;
    let mut round_trip_fail: Vec<String> = Vec::new();
    let mut dump_total = 0u32;
    let mut dump_match = 0u32;
    let mut dump_mismatches: Vec<String> = Vec::new();

    for path in &files {
        let content = fs::read_to_string(path).expect("read .dat file");
        let fname = path.file_name().unwrap().to_string_lossy().to_string();
        for (idx, case) in parse_dat(&content).into_iter().enumerate() {
            if case.is_fragment {
                fragments_skipped += 1;
                continue;
            }
            total += 1;
            let result = parse(&case.data);
            let our_text = HtmlSyntaxNode::new_root(result.green.clone()).text().to_string();
            if our_text == case.data {
                round_trip_ok += 1;
            } else {
                round_trip_fail.push(format!("{fname}#{idx}"));
            }

            if let Some(expected) = &case.expected_document {
                dump_total += 1;
                let tokens = tokenize_decoded(&case.data);
                let ours = dump(&tokens);
                if ours.trim_end() == expected.trim_end() {
                    dump_match += 1;
                } else if dump_mismatches.len() < 2000 {
                    dump_mismatches.push(format!(
                        "=== {fname}#{idx} ===\n--- data ---\n{}\n--- expected ---\n{expected}\n--- ours ---\n{ours}\n",
                        case.data
                    ));
                }
            }
        }
    }

    fs::write("/tmp/html_notwf_roundtrip.txt", round_trip_fail.join("\n")).ok();
    fs::write("/tmp/html_dump_mismatches.txt", dump_mismatches.join("\n\n")).ok();

    println!("== HTML conformance (html5lib-tests tree-construction, pinned subset) ==");
    println!("test cases: {total} (+ {fragments_skipped} #document-fragment cases skipped, not supported)");
    println!();
    println!(
        "round trip (our lossless CST == original #data bytes): {round_trip_ok}/{total} ({:.1}%)",
        100.0 * round_trip_ok as f64 / total as f64
    );
    if !round_trip_fail.is_empty() {
        println!("  (full list written to /tmp/html_notwf_roundtrip.txt)");
    }
    println!();
    println!(
        "approximate tree match vs. expected #document (informational; not required to be zero): {dump_match}/{dump_total} ({:.1}%)",
        100.0 * dump_match as f64 / dump_total as f64
    );
    println!("  (mismatches written to /tmp/html_dump_mismatches.txt for manual review)");
}
