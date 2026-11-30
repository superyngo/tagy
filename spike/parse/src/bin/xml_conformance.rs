//! O4 spike step 2: runs the strict/lenient XML parser over the W3C XML
//! Conformance Test Suite manifest and reports pass rates.
//! Throwaway; see docs/plan/2026-11-30-o4-spike.md.

use spike_parse::syntax_kind::SyntaxNode;
use spike_parse::xml::{parse, Mode};
use std::fs;
use std::path::Path;

#[derive(serde::Deserialize)]
struct Entry {
    path: String,
    #[serde(rename = "type")]
    typ: String,
}

fn full_text(green: rowan::GreenNode) -> String {
    SyntaxNode::new_root(green).text().to_string()
}

fn main() {
    let corpus_root = Path::new("../corpus/xml/xmlconf/xmlconf");
    let manifest_path = Path::new("../corpus/xml/manifest.json");
    let manifest: Vec<Entry> =
        serde_json::from_str(&fs::read_to_string(manifest_path).expect("read manifest"))
            .expect("parse manifest");

    let mut decode_failed = 0u32;
    let mut skipped_error_type = 0u32;

    // valid/invalid: strict must succeed and round-trip byte-identical.
    let mut wf_total = 0u32;
    let mut wf_ok = 0u32;
    let mut wf_failures: Vec<String> = Vec::new();

    // not-wf: strict must fail.
    let mut notwf_total = 0u32;
    let mut notwf_rejected = 0u32;
    let mut notwf_failures: Vec<String> = Vec::new();

    // not-wf (subset): lenient must produce a tree whose text reparses strictly OK.
    let mut heal_total = 0u32;
    let mut heal_ok = 0u32;

    for (i, e) in manifest.iter().enumerate() {
        if i % 10 == 0 {
            eprintln!("progress: {i}/{} ({})", manifest.len(), e.path);
        }
        if e.typ == "error" {
            skipped_error_type += 1;
            continue;
        }
        let fpath = corpus_root.join(&e.path);
        let bytes = match fs::read(&fpath) {
            Ok(b) => b,
            Err(_) => {
                decode_failed += 1;
                continue;
            }
        };
        let src = match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => {
                decode_failed += 1;
                continue;
            }
        };

        if e.typ == "valid" || e.typ == "invalid" {
            wf_total += 1;
            let r = parse(&src, Mode::Strict);
            let roundtrip_ok = !r.fatal && full_text(r.green.clone()) == src;
            if !r.fatal && roundtrip_ok {
                wf_ok += 1;
            } else if wf_failures.len() < 15 {
                wf_failures.push(format!(
                    "{} (fatal={}, roundtrip_ok={}, first_err={:?})",
                    e.path,
                    r.fatal,
                    roundtrip_ok,
                    r.errors.first().map(|x| x.message.clone())
                ));
            }
        } else if e.typ == "not-wf" {
            notwf_total += 1;
            let r = parse(&src, Mode::Strict);
            if r.fatal {
                notwf_rejected += 1;
            } else {
                notwf_failures.push(e.path.clone());
            }

            if r.fatal {
                heal_total += 1;
                let lenient = parse(&src, Mode::Lenient);
                let healed_text = full_text(lenient.green);
                let reparsed = parse(&healed_text, Mode::Strict);
                if !reparsed.fatal {
                    heal_ok += 1;
                }
            }
        }
    }

    println!("== XML conformance (W3C XML Conformance Test Suite, subset) ==");
    println!("manifest entries: {}", manifest.len());
    println!("skipped (TYPE=error, undefined behavior): {skipped_error_type}");
    println!("skipped (decode failure, non-UTF-8 corpus file): {decode_failed}");
    println!();
    println!(
        "valid+invalid (must parse + round-trip byte-identical): {wf_ok}/{wf_total} ({:.1}%)",
        100.0 * wf_ok as f64 / wf_total.max(1) as f64
    );
    for f in &wf_failures {
        println!("  FAIL {f}");
    }
    println!();
    println!(
        "not-wf (strict must reject): {notwf_rejected}/{notwf_total} ({:.1}%)",
        100.0 * notwf_rejected as f64 / notwf_total.max(1) as f64
    );
    std::fs::write("/tmp/notwf_missed.txt", notwf_failures.join("\n")).unwrap();
    println!("  ({} not rejected; full list written to /tmp/notwf_missed.txt)", notwf_failures.len());
    println!();
    println!(
        "not-wf healed by lenient mode (repaired text reparses strictly): {heal_ok}/{heal_total} ({:.1}%)",
        100.0 * heal_ok as f64 / heal_total.max(1) as f64
    );
}
