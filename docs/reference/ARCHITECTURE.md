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
  tree). `project.rs` walks a parsed rowan tree into the ordered top-level Nodes, assigning
  `NodeId`s depth-first in source order. `view.rs` flattens that tree into View rows, applying the
  default collapse rule (W5, W9) and a session-only collapse-state override.
- `src/session.rs` / `src/snapshot.rs`: the Session seam — the only public surface (`Session::
  load`, `dispatch`, `snapshot`, `serialize`) and the Snapshot/View row shapes hosts read. Current
  scope: one Source format (XML, strict parse), read-only (select and toggle-collapse are the
  only Intents; `serialize` always returns the original text unchanged).
- `examples/smoke.rs`: a manual smoke-test binary, not a host — loads a file from argv and prints
  its rows plus a round-trip check.

## Testing

- `tests/roundtrip.rs`: Session-seam integration tests (load, dispatch, snapshot, serialize) —
  the pattern every later test should follow (per the O1 spec's Testing Decisions: "a good test
  drives the Session only").
- `tests/no_fs_gate.rs`: fails if `tagy-core`'s runtime code uses `std::fs`, `std::process`, or
  `std::env`.
- Unit tests under `src/syntax/xml.rs`, `src/tree/project.rs`, and `src/tree/view.rs` cover parser
  round-tripping and tree/view-layer behavior below the Session seam.
