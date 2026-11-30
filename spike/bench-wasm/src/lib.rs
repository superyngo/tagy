//! O4 spike step 6: web-side load timings. Thin `wasm-bindgen` wrapper
//! around `spike-parse`'s three profiles; built with `wasm-pack build
//! --target nodejs` and timed from `spike/bench/run-web.cjs` (Node is a
//! proxy for the browser, per docs/plan/2026-11-30-o4-spike.md). Each
//! function returns the parsed tree's byte length so the caller can print
//! it, which keeps the call from being optimized away as dead code; the
//! timing itself is taken on the JS side with `performance.now()`.
//! Throwaway code.

use spike_parse::xml::{self, Mode};
use spike_parse::{html, markdown};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn parse_xml(src: &str) -> u32 {
    let r = xml::parse(src, Mode::Strict);
    assert!(!r.fatal);
    u32::from(r.green.text_len())
}

#[wasm_bindgen]
pub fn parse_html(src: &str) -> u32 {
    u32::from(html::parse(src).green.text_len())
}

#[wasm_bindgen]
pub fn parse_markdown(src: &str) -> u32 {
    u32::from(markdown::parse(src).green.text_len())
}
