# tagy architecture

Current state only — see [ADR 0001](../adr/0001-tagy-architecture.md) for why.

## Workspace

- `Cargo.toml` (root): a Cargo workspace. One member so far: `crates/tagy-core`.
- `crates/tagy-core`: the only crate that exists. Pure Rust, `publish = false`; no file I/O (see
  its own `tests/no_fs_gate.rs`); builds for `wasm32-unknown-unknown`
  (`cargo check -p tagy-core --target wasm32-unknown-unknown`).

No `tagy-tui`, `tagy-ffi`, `web/`, or `tagy-tauri` yet — each lands with the plan that first needs
a host.

## tagy-core

- `src/syntax/`: the rowan syntax layer. `mod.rs` holds the `SyntaxKind` vocabulary and the
  `rowan::Language` impl (one vocabulary per Source format; XML-only so far). `xml.rs` is a
  hand-written strict-mode XML lexer/parser, ported from `spike/parse/src/xml.rs`'s strict
  profile — well-formedness only, no DTD validation, no lenient/Repair healing yet.
- `src/tree/`: the Document tree. `node.rs` defines `Node`/`NodeId`/`NodeKind` (W8, §Document
  tree), plus a source span per editable span (a Leaf's content span — a Declaration's is its body
  only, delimiters excluded — an Element's open/close tag-name spans and whole open-tag span).
  `project.rs` walks a parsed rowan tree into the ordered top-level Nodes, assigning `NodeId`s
  depth-first in source order and capturing those spans.
  `view.rs` flattens that tree into View rows, applying the default collapse rule (W5, W9) and a
  session-only collapse-state override.
- `src/edit.rs`: the Edit pipeline mechanism (§Edit pipeline). Splices one or more byte-range text
  replacements into the source, reparses the *whole* document, and projects it again, returning
  the new `(text, nodes)` only if parsing succeeds and the caller's shape check passes —
  otherwise a `Refusal` and the Session is untouched. No Intent-specific knowledge lives here;
  `assert_same_shape_except` is the shared "only this one Node changed" comparison every mutating
  Intent's shape check calls.
- `src/session.rs` / `src/snapshot.rs`: the Session seam — the only public surface (`Session::
  load`, `dispatch`, `snapshot`, `serialize`) and the Snapshot/View row shapes hosts read. Current
  scope: one Source format (XML, strict parse). Intents: `SelectNode`/`ToggleCollapse` (read-only,
  M1); `EditText`/`RenameTag`/`SetAttribute`/`RemoveAttribute` (M2); `RenameAttribute`/
  `EditComment`/`EditDeclaration` (M3) — every mutating Intent only ever changes a Node's content,
  never the tree's shape; `dispatch` returns `Result<(), Refusal>`; `serialize` returns the live
  text reflecting every committed edit.
- `examples/smoke.rs`: a manual smoke-test binary, not a host — loads a file from argv and prints
  its rows plus a round-trip check.

## Testing

- `tests/roundtrip.rs`: Session-seam integration tests (load, dispatch, snapshot, serialize) —
  the pattern every later test should follow (per the O1 spec's Testing Decisions: "a good test
  drives the Session only").
- `tests/intents.rs`: Session-seam integration tests for M2/M3's seven mutating Intents — one
  success and one refusal path per Intent, plus a hand-rolled "changed only the targeted span"
  byte-diff check per success case.
- `tests/no_fs_gate.rs`: fails if `tagy-core`'s runtime code uses `std::fs`, `std::process`, or
  `std::env`.
- Unit tests under `src/syntax/xml.rs`, `src/tree/project.rs`, and `src/tree/view.rs` cover parser
  round-tripping and tree/view-layer behavior below the Session seam.
