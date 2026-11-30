//! O4 spike step 5: edit pipeline (partial reparse). Measures three editing
//! **Intent**s — rename an **Element**, edit an **Attribute** value, insert
//! a child — against a 10 MB generated XML fixture
//! (`spike/corpus/gen-10mb.sh`, not committed). For each: partial reparse
//! via `spike_parse::edit::reparse` vs. a full `spike_parse::xml::parse` of
//! the same edited text; the two resulting trees must be identical, and
//! only the partial-reparse time counts against the 50 ms/Intent budget
//! (the full reparse is the correctness baseline, not the measured
//! operation). Throwaway; see docs/plan/2026-11-30-o4-spike.md.

use rowan::NodeOrToken;
use spike_parse::edit;
use spike_parse::syntax_kind::{Lang, SyntaxNode};
use spike_parse::xml::{self, Mode};
use std::ops::Range;
use std::time::Instant;

/// A full, indented (kind, text) dump — used only to assert two trees are
/// structurally identical, independent of green-tree interning.
fn dump(node: &SyntaxNode) -> String {
    fn go(node: &rowan::SyntaxNode<Lang>, depth: usize, out: &mut String) {
        for child in node.children_with_tokens() {
            out.push_str(&"  ".repeat(depth));
            match child {
                NodeOrToken::Node(n) => {
                    out.push_str(&format!("{:?}\n", n.kind()));
                    go(&n, depth + 1, out);
                }
                NodeOrToken::Token(t) => {
                    out.push_str(&format!("{:?} {:?}\n", t.kind(), t.text()));
                }
            }
        }
    }
    let mut out = String::new();
    go(node, 0, &mut out);
    out
}

struct Intent {
    name: &'static str,
    edit: Range<usize>,
    replacement: String,
}

fn main() {
    let path = "../corpus/10mb/xml-flat.xml";
    let full_src = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{path}: {e} -- run spike/corpus/gen-10mb.sh first"));

    println!("== Edit pipeline (partial reparse) ==");
    println!("fixture: {path} ({} bytes)\n", full_src.len());

    let t0 = Instant::now();
    let parsed = xml::parse(&full_src, Mode::Strict);
    assert!(!parsed.fatal, "fixture must be well-formed");
    let root = SyntaxNode::new_root(parsed.green);
    println!("(full parse of the fixture, for reference: {:?})\n", t0.elapsed());

    let ref_pos = full_src.find("<ref target=").expect("fixture has a <ref/> element") + 1;
    let mid = full_src.len() / 2;
    let attr_pos = mid
        + full_src[mid..]
            .find("status=\"active\"")
            .expect("fixture has status=\"active\" past its midpoint")
        + "status=\"".len();
    let insert_pos = full_src.rfind("</section>").expect("fixture has a </section>");

    let intents = [
        Intent {
            name: "rename an Element",
            edit: ref_pos..ref_pos + "ref".len(),
            replacement: "reference".to_string(),
        },
        Intent {
            name: "edit an Attribute value",
            edit: attr_pos..attr_pos + "active".len(),
            replacement: "archived".to_string(),
        },
        Intent {
            name: "insert a child",
            edit: insert_pos..insert_pos,
            replacement: "<note>new</note>\n  ".to_string(),
        },
    ];

    let mut all_identical = true;
    let mut all_within_budget = true;
    for intent in &intents {
        let t_partial = Instant::now();
        let (new_src, new_root, touched) = edit::reparse(
            Mode::Strict,
            &full_src,
            &root,
            intent.edit.clone(),
            &intent.replacement,
        );
        let partial_elapsed = t_partial.elapsed();

        let t_full = Instant::now();
        let full_reparsed = xml::parse(&new_src, Mode::Strict);
        let full_elapsed = t_full.elapsed();
        assert!(!full_reparsed.fatal, "{}: edited document must stay well-formed", intent.name);
        let full_root = SyntaxNode::new_root(full_reparsed.green);

        let identical = dump(&new_root) == dump(&full_root);
        all_identical &= identical;
        let within_budget = partial_elapsed.as_millis() <= 50;
        all_within_budget &= within_budget;

        println!(
            "{:<28} partial {partial_elapsed:>10?} (touched {touched} of {} bytes)  full reparse (baseline) {full_elapsed:>10?}  identical trees: {identical}  within 50ms budget: {within_budget}",
            intent.name,
            full_src.len(),
        );
    }

    println!("\nall intents identical to a full reparse: {all_identical}");
    println!("all intents within the 50 ms/Intent native budget: {all_within_budget}");
}
