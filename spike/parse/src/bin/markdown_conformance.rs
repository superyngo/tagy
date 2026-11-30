//! Harness measuring the Markdown profile against the CommonMark 0.31.2 spec
//! examples. Throwaway; see docs/plan/2026-11-30-o4-spike.md.

use serde::Deserialize;
use spike_parse::markdown::MdSyntaxNode;
use std::collections::BTreeSet;
use std::fs;

#[derive(Deserialize)]
struct Case {
    markdown: String,
    #[allow(dead_code)]
    html: String,
    example: u32,
    section: String,
}

fn main() {
    let data = fs::read_to_string("../corpus/markdown/spec.json").expect("read spec.json");
    let cases: Vec<Case> = serde_json::from_str(&data).expect("parse spec.json");

    let total = cases.len();
    let mut round_trip_ok = 0u32;
    let mut round_trip_fail: Vec<String> = Vec::new();
    let mut kinds_seen: BTreeSet<String> = BTreeSet::new();

    for case in &cases {
        let result = spike_parse::markdown::parse(&case.markdown);
        let node = MdSyntaxNode::new_root(result.green);

        for token in node.descendants_with_tokens() {
            kinds_seen.insert(format!("{:?}", token.kind()));
        }

        if node.text().to_string() == case.markdown {
            round_trip_ok += 1;
        } else {
            round_trip_fail.push(format!("example {} ({})", case.example, case.section));
        }
    }

    fs::write(
        "/tmp/markdown_notwf_roundtrip.txt",
        round_trip_fail.join("\n"),
    )
    .ok();

    println!("== Markdown conformance (CommonMark 0.31.2 spec examples) ==");
    println!("test cases: {total}");
    println!();
    println!(
        "round trip (our lossless CST == original `markdown` bytes): {round_trip_ok}/{total} ({:.1}%)",
        100.0 * round_trip_ok as f64 / total as f64
    );
    if !round_trip_fail.is_empty() {
        println!("  (full list written to /tmp/markdown_notwf_roundtrip.txt)");
    }
    println!();
    println!("SyntaxKinds observed across the corpus ({}):", kinds_seen.len());
    for k in &kinds_seen {
        println!("  {k}");
    }
}
