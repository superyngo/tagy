//! O4 spike step 6: native load timings. Loads each 10 MB fixture
//! (`spike/corpus/gen-10mb.sh`, not committed) with the matching profile and
//! times the whole load (read file + parse), against the native budget of
//! 1 s per file. The web-side measurement (wasm-bindgen under Node, proxy
//! for the browser) lives in `spike/bench-wasm/` + `spike/bench/run-web.cjs`.
//! Throwaway code; see docs/plan/2026-11-30-o4-spike.md.

use spike_parse::xml::{self, Mode};
use spike_parse::{html, markdown};
use std::time::{Duration, Instant};

const BUDGET: Duration = Duration::from_secs(1);

fn load(name: &str, path: &str, parse: impl FnOnce(&str)) {
    let t0 = Instant::now();
    let src = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{path}: {e} -- run spike/corpus/gen-10mb.sh first"));
    parse(&src);
    let elapsed = t0.elapsed();
    let within_budget = elapsed <= BUDGET;
    println!(
        "{name:<14} {path:<34} {:>10} bytes  {elapsed:>10?}  within 1s native budget: {within_budget}",
        src.len(),
    );
}

fn main() {
    println!("== Load timings (native) ==\n");
    load("xml-flat", "../corpus/10mb/xml-flat.xml", |src| {
        let r = xml::parse(src, Mode::Strict);
        assert!(!r.fatal);
    });
    load("xml-deep", "../corpus/10mb/xml-deep.xml", |src| {
        let r = xml::parse(src, Mode::Strict);
        assert!(!r.fatal);
    });
    load("html-concat", "../corpus/10mb/html-concat.html", |src| {
        html::parse(src);
    });
    load("markdown-long", "../corpus/10mb/markdown-long.md", |src| {
        markdown::parse(src);
    });
}
