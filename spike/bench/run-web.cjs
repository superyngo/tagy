// O4 spike step 6: web-side load timings, Node as a proxy for the browser
// (docs/plan/2026-11-30-o4-spike.md). Loads the wasm-bindgen module built
// by `wasm-pack build --target nodejs --release` in spike/bench-wasm/, and
// times each 10 MB fixture's parse against the 3s web budget.
'use strict';
const path = require('path');
const fs = require('fs');
const wasm = require(path.join(__dirname, '..', 'bench-wasm', 'pkg', 'spike_bench_wasm.js'));

const BUDGET_MS = 3000;
const CORPUS = path.join(__dirname, '..', 'corpus', '10mb');

function load(name, file, parseFn) {
  const filePath = path.join(CORPUS, file);
  if (!fs.existsSync(filePath)) {
    throw new Error(`${filePath}: not found -- run spike/corpus/gen-10mb.sh first`);
  }
  const t0 = performance.now();
  const src = fs.readFileSync(filePath, 'utf8');
  const textLen = parseFn(src);
  const elapsed = performance.now() - t0;
  const withinBudget = elapsed <= BUDGET_MS;
  console.log(
    `${name.padEnd(14)} ${file.padEnd(20)} ${String(Buffer.byteLength(src)).padStart(10)} bytes  ` +
    `${elapsed.toFixed(1).padStart(10)} ms  (tree ${textLen} bytes)  within 3s web budget: ${withinBudget}`
  );
  return withinBudget;
}

console.log('== Load timings (web, via Node as a browser proxy) ==\n');
const results = [
  load('xml-flat', 'xml-flat.xml', wasm.parse_xml),
  load('xml-deep', 'xml-deep.xml', wasm.parse_xml),
  load('html-concat', 'html-concat.html', wasm.parse_html),
  load('markdown-long', 'markdown-long.md', wasm.parse_markdown),
];
if (!results.every(Boolean)) {
  process.exitCode = 1;
}
