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
  only, delimiters excluded — an Element's open/close tag-name spans and whole open-tag span), and
  a whole-Node span (delimiters included) used to splice `InsertNode`/`DeleteNode`/`Wrap`/
  `Unwrap`/`Remark`/`Unremark`.
  `project.rs` walks a parsed rowan tree into the ordered top-level Nodes, assigning `NodeId`s
  depth-first in source order, capturing those spans, and returning the next never-yet-used id
  alongside the Nodes so `Session::load` can seed its own id allocator.
  `view.rs` flattens that tree into View rows, applying the default collapse rule (W5, W9) and a
  session-only collapse-state override.
- `src/edit.rs`: the Edit pipeline mechanism (§Edit pipeline). `apply` splices one or more
  byte-range text replacements into the source, reparses the *whole* document, and projects it
  again, returning the new `(text, nodes)` only if parsing succeeds and the caller's shape check
  passes — otherwise a `Refusal` and the Session is untouched; `assert_same_shape_except` is the
  shared "only this one Node changed" comparison every content-only Intent's shape check calls.
  `apply_structural` is the M4 counterpart for Intents that change Node count: it splices, reparses
  and projects the same way, then `structural_replace` carries every untouched Node's old id
  across the edit (locating it by `locate`'s index path, since the fresh reparse's ids are
  meaningless) and `splice` assigns fresh ids, recursively, to the one parent/range the edit
  actually touched. `splice` also tolerates two special shapes, ahead of that default: a delete
  whose two immediate neighbors are both plain Text Nodes merges them into one on reparse (two
  text runs joining once whatever separated them is gone) — `merge_boundary_text` carries it
  rather than refusing it; and a `Wrap`/`Unwrap` of a single Node — `wrap_shape`/`unwrap_shape`
  (M5) carry the surviving Node(s)' ids across the shape change, `unwrap_shape` additionally
  tolerating the same kind of boundary text merge at either (or both) edges of the hoisted
  children, since hoisting them can newly put a plain Text child next to a plain Text Node that
  used to sit outside the unwrapped Element. `unwrap_shape`'s single-Node-group branch falls back
  to the default path (`Ok(None)`) instead of a hard error when a Node there doesn't actually
  match by content (M6) — the same guard `wrap_shape` already had — which is what lets `Remark`'s
  common one-child-Element shape fall through correctly instead of a spurious `Refusal`.
- `src/session.rs` / `src/snapshot.rs`: the Session seam — the only public surface (`Session::
  load`, `dispatch`, `snapshot`, `serialize`) and the Snapshot/View row shapes hosts read. Current
  scope: one Source format (XML, strict parse). Intents: `SelectNode`/`ToggleCollapse` (read-only,
  M1); `EditText`/`RenameTag`/`SetAttribute`/`RemoveAttribute` (M2); `RenameAttribute`/
  `EditComment`/`EditDeclaration` (M3) — none of which change the tree's shape; `InsertNode`/
  `DeleteNode` (M4), `Wrap`/`Unwrap` (M5), `Remark`/`Unremark` (M6) — the Intents that change
  Node count, Node-only (no Extent yet). `Wrap`/`Unwrap` carry the surviving Node(s)' ids across
  their shape change; `Remark`/`Unremark` do not — a `Remark`'d Node (or run of adjacent
  siblings) becomes a Comment with a fresh id, and `Unremark` gives every restored Node a fresh
  id too (§Node identity). `Remark` targets `Vec<NodeId>`, the first multi-target Intent: refused
  unless every id exists, shares one parent, and the set's indices (sorted) are a contiguous,
  gap-free, repeat-free run. `Session`
  keeps a `next_id` counter, seeded at `load`, that only ever grows. `dispatch` returns
  `Result<(), Refusal>`; `serialize` returns the live text reflecting every committed edit.
- `examples/smoke.rs`: a manual smoke-test binary, not a host — loads a file from argv and prints
  its rows plus a round-trip check.

## Testing

- `tests/roundtrip.rs`: Session-seam integration tests (load, dispatch, snapshot, serialize) —
  the pattern every later test should follow (per the O1 spec's Testing Decisions: "a good test
  drives the Session only").
- `tests/intents.rs`: Session-seam integration tests for M2-M6's thirteen mutating Intents — one
  success and one refusal path per Intent, a hand-rolled "changed only the targeted span"
  byte-diff check per content-only success case, and for `InsertNode`/`DeleteNode`/`Wrap`/
  `Unwrap`/`Remark`/`Unremark` an "every untouched Node kept its id, every new/restored Node got
  a fresh one" check instead, since those change Node count. `Remark`'s contiguity validation
  gets its own refusal tests (different parents, a gap between targets).
- `tests/no_fs_gate.rs`: fails if `tagy-core`'s runtime code uses `std::fs`, `std::process`, or
  `std::env`.
- Unit tests under `src/syntax/xml.rs`, `src/tree/project.rs`, and `src/tree/view.rs` cover parser
  round-tripping and tree/view-layer behavior below the Session seam.
