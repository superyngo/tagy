# tagy-core M1: workspace, Document tree, and a read-only Session (XML)

Status: Draft — awaiting owner approval before any task starts

**Goal:** stand up `tagy-core` and its **Session** seam end-to-end for one **Source format**
only — XML, strict parsing — read-only. Load an XML file into a **Document tree**, hand back a
**Snapshot** of **View rows**, and **Serialize** unchanged. No document-mutating **Intent** yet;
those are a later plan (M2, the **Edit pipeline**). This is the first code in the repo, so it
also promotes **W11** (BACKLOG) to an ADR.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved). Section refs below
(§name) point into it. Parser choices are confirmed by `docs/plan/2026-11-30-o4-spike.md` (O4);
`spike/parse/src/xml.rs`'s strict profile is the starting point for Task 2, ported and adapted,
not copied wholesale — the spike's own code stays in `spike/` as a reference, untouched.

**Terminology:** follows `docs/reference/glossary.md` — **Node**, **Element**, **Leaf node**,
**Text node**, **Comment**, **Declaration**, **Document tree**, **View row**, **Session**,
**Intent**, **Snapshot**.

## Not in M1

Left to later plans, each a BACKLOG row of its own once this one is done:

- HTML and Markdown parsers (§Architecture only names them; §Edit pipeline and the O4 spike cover
  all three, M1 takes XML alone to keep the first slice small).
- XML lenient parsing and **Repair** (§Files that do not parse); M1's `Session::load` on a file
  that does not parse strictly is a hard error, not a proposal.
- The **Edit pipeline** and every mutating **Intent**: edit text, rename tag, **Attribute**
  add/edit/rename/remove, insert/delete **Node**, **Wrap**/**Unwrap**, **Comment** edit/insert,
  **Remark**, **Declaration** body edit, Raw pane Apply/Cancel, undo/redo, move/copy/cut/paste,
  search/filter.
- **Detail panel**, **Breadcrumb**, **Problems** (O2), **Resource requests** (O3) — all deferred
  **Snapshot** fields; M1's **Snapshot** is a strict subset of the spec's full shape (windowed
  **View rows** + total count only), documented as such in Task 5.
- **Front matter** (XML has none) and the full **Declaration** kind table — M1 uses one generic
  **Declaration** kind for every `<? ?>`/`<!DOCTYPE>`/comment-adjacent construct the XML parser
  already produces; splitting kinds is M2+ work.
- **Dialect detection** beyond recognizing a `.xml` extension.
- Any real host (`tagy-tui`, `tagy-ffi`, `web/`, `tagy-tauri`) — M1 adds one `examples/` binary
  inside `tagy-core` for manual smoke-testing only, not a host.
- **Format**, **Lint** (O2), **Validate** (O3) — separate specs, separate plans.

## File structure

```
Cargo.toml                      workspace root, members = ["crates/tagy-core"]
crates/tagy-core/
  Cargo.toml
  src/
    lib.rs                      re-exports: Session, Snapshot, ViewRow, Intent, NodeId
    syntax/
      mod.rs                   rowan Language impl, SyntaxKind enum (XML-only node/token kinds)
      xml.rs                   hand-written strict XML lexer + parser -> rowan (ported from
                                spike/parse/src/xml.rs's strict profile)
    tree/
      mod.rs                   re-exports
      node.rs                  NodeId (W8), NodeKind (Element | Text | Comment | Declaration)
      project.rs               rowan SyntaxNode -> Document tree, assigns NodeId at load
      view.rs                  ViewRow, default collapse rule (W5 provisional, W9)
    session.rs                 Session: load, dispatch(SelectNode | ToggleCollapse), snapshot,
                                serialize
    snapshot.rs                Snapshot, ViewRow public shapes
  examples/
    smoke.rs                   load a file given on argv, print row count + every ViewRow +
                                re-serialized text; manual sanity only, not a host
  tests/
    fixtures/                  small hand-picked XML files: odd whitespace, CRLF, mixed quoting,
                                entities, CDATA, comments, multiple Declaration kinds
    roundtrip.rs                load -> serialize byte-identical, one case per fixture
    view_rows.rs                default collapse rule; NodeId stability across unrelated
                                dispatches (§Testing Decisions "Identity" group, read-only slice)
    no_fs_gate.rs               tagy-core has no file-system access (confy's no_fs_gate.rs
                                pattern — adapt, do not copy verbatim)
```

## Task 1: Workspace skeleton

**Files:** create `Cargo.toml` (root), `crates/tagy-core/Cargo.toml`, `crates/tagy-core/src/lib.rs`

- [ ] Root `Cargo.toml`: `[workspace]` with `members = ["crates/tagy-core"]`.
- [ ] `crates/tagy-core/Cargo.toml`: `rowan`, `unicode-ident` (the spike's fix for non-ASCII
      names). No `serde`/`wasm-bindgen` yet — M1 has no wire contract to serialize, that lands
      with `tagy-ffi` in a later plan; the crate still must build for the wasm target without
      them.
- [ ] `lib.rs`: empty module declarations only.

**Acceptance:** `cargo build -p tagy-core` and
`cargo check -p tagy-core --target wasm32-unknown-unknown` both succeed on the empty crate.

## Task 2: rowan syntax layer + XML strict parser

**Files:** create `crates/tagy-core/src/syntax/{mod.rs,xml.rs}`

- [ ] `SyntaxKind` enum and `rowan::Language` impl, named for tagy (not reusing the spike's own
      enum — it is throwaway per the O4 spike's own Layout note).
- [ ] Port the spike's strict XML profile (`spike/parse/src/xml.rs`): hand-written recursive-
      descent lexer + parser into `rowan`, well-formedness only, no DTD markup-declaration
      grammar (the spike's own recorded gap, BACKLOG W23 — carried over unchanged, not M1's
      problem to fix).
- [ ] No lenient profile, no `Repair` healing — strict only.

**Acceptance:** the crate's own `tests/fixtures/*.xml` round-trip byte-identical
(`text == reparsed.to_string()`). Separately, point a `--ignored` conformance test at the same
corpus directory `spike/corpus/fetch.sh` already populates (not re-fetched, not duplicated) and
confirm the valid+invalid subset (554 files per the O4 spike) still round-trips 100% through the
ported parser — a regression check against the spike's own measurement, run manually/CI-only,
not part of every `cargo test`.

## Task 3: Document tree projection and Node identity (W8, §Document tree, §Node identity)

**Files:** create `crates/tagy-core/src/tree/{mod.rs,node.rs,project.rs}`

- [ ] `NodeId`: an opaque newtype (not a reusable array index), assigned at load by walking the
      `rowan` tree depth-first in source order.
- [ ] `NodeKind`: `Element { tag, attributes: Vec<(String, String)> }` (ordered, per §Document
      tree) and `Leaf(LeafKind)` where `LeafKind` is `Text { cdata: bool }`, `Comment`, or
      `Declaration` (one generic kind in M1, see "Not in M1").
- [ ] `project`: `rowan::SyntaxNode` (XML profile output) -> a tree of `Node`s with IDs assigned.

**Acceptance:** loading the same text twice in the same process assigns IDs in the same order
(determinism, not a specific numeric scheme). A **CDATA** section projects as a `Text` leaf with
the flag set, per §CDATA.

## Task 4: View rows and default collapse (W5 provisional, W9, §View rows and collapse)

**Files:** create `crates/tagy-core/src/tree/view.rs`

- [ ] `ViewRow { id: NodeId, depth: u32, kind: NodeKind, text: String }`. An **Element** row's
      `text` is tag + attributes, untruncated — truncation is a host's job per spec.
- [ ] Default collapse rule: an **Element** whose children include a non-whitespace **Text
      node** collapses into one row; an element-only **Element** expands. Collapse is
      session-only view state (not written to the document), toggled by `ToggleCollapse`
      (Task 5).

**Acceptance:** unit tests pin the default-collapse rule on a mixed-content fixture and an
element-only fixture (§Testing Decisions "Leaf node variants... appear as the right rows", M1's
read-only slice of it).

## Task 5: the Session seam — Load, Snapshot, Serialize, two read-only Intents

**Files:** create `crates/tagy-core/src/{session.rs,snapshot.rs}`

- [ ] `Session::load(text: &str, file_name: &str) -> Session`. **Source format** detection: `.xml`
      only; any other extension is a hard `panic!`/`Result::Err` boundary for M1 (real **Dialect
      detection** is out of scope here, see "Not in M1"). A file that is not well-formed is a
      hard load error in M1 (no **Repair** yet — see "Not in M1").
- [ ] `Session::dispatch(intent) -> ()` for exactly two **Intents**: `SelectNode(NodeId)`,
      `ToggleCollapse(NodeId)`. Neither touches the document text.
- [ ] `Session::snapshot(range) -> Snapshot`: windowed **View rows** + total row count only. This
      is a strict subset of the spec's full **Snapshot** shape (§The Session seam); the struct
      doc comment says so, so nobody mistakes it for the final wire contract.
- [ ] `Session::serialize() -> String`: must equal the original text, unchanged, in M1 (no edits
      are possible yet).

**Acceptance:** every test in this task drives the **Session** only — load, dispatch, snapshot,
serialize — never reaching into `syntax`/`tree` internals (§Testing Decisions, "a good test
drives the Session only"). `examples/smoke.rs` loads a real file from argv and prints its row
count, every row, and the re-serialized text matches the input byte-for-byte.

## Task 6: wasm32 and no-file-system gates

**Files:** `crates/tagy-core/tests/no_fs_gate.rs`; a CI workflow if none exists yet, otherwise a
documented local command

- [ ] `cargo check -p tagy-core --target wasm32-unknown-unknown` passes with the full M1 surface
      (not just the Task 1 empty crate).
- [ ] A `no_fs_gate` test adapted from confy's own (`~/repos/confy/crates/confy-core/tests/
      no_fs_gate.rs` if present) asserting `tagy-core` depends on nothing that opens files.
- [ ] Check first whether this repo has any CI workflow at all; if not, this task only documents
      the two local commands above in `docs/reference/README.md`'s "Machine-checked" line — adding
      CI itself is out of scope for M1 unless the owner asks for it here.

**Acceptance:** both checks pass locally; documented, not silently assumed.

## Task 7: ADR 0001 and `docs/reference/ARCHITECTURE.md`

**Files:** create `docs/adr/0001-tagy-architecture.md`, `docs/reference/ARCHITECTURE.md`; edit
`docs/plan/BACKLOG.md` (W11 Watching -> Done), `docs/adr/README.md`, `docs/reference/README.md`

- [ ] W11's own trigger text ("First code lands — promote to an ADR and
      `docs/reference/ARCHITECTURE.md`") fires once this plan's code lands. Write ADR 0001: the
      `tagy-core`/`tagy-tui`/`tagy-ffi`/`web/`/`tagy-tauri` split, why (confy's own architecture,
      reused), alternatives not taken (a single native-only crate; a direct web framework without
      a wasm core) and why they were rejected.
- [ ] `docs/reference/ARCHITECTURE.md`: current-behavior description of the workspace as it
      stands after M1 (one crate, no hosts yet) — not a restatement of the ADR's reasoning.
- [ ] Move the W11 row from BACKLOG's Watching table to Done, `Closed by` this task's commit —
      same mechanics as an Open row closing, since the row's own trigger has now fired and been
      acted on.

**Acceptance:** `docs/adr/README.md`'s table gains row `0001`; `CONTEXT.md`'s reading order
already points at `docs/adr/README.md`, no further wiring needed.

## Build-order rationale

Tasks 1-2 stand up the parse foundation first (highest technical risk, per the O4 spike's own
"de-risk first" lesson, confirmed there rather than guessed here). Task 3-4 build the read-only
**Document tree**/**View row** layer on top, unit-tested in isolation. Task 5 wires both into the
one seam the spec's own Testing Decisions insist on testing through. Tasks 6-7 are gates and
paperwork that only make sense once real code exists to check and document.

## Open questions for the owner

- Confirm the M1 cut above (XML strict, read-only, two Intents) is the right first slice, versus
  a smaller or larger one.
- `examples/smoke.rs` vs. a throwaway `tagy-tui` stub crate — the plan picks the example as
  smaller surface; say if an actual (even minimal) TUI host is wanted this early instead.
- Whether to add CI now (Task 6) or defer it to whenever `tagy-tui`/`web/` land and there is a
  real build matrix to run.
