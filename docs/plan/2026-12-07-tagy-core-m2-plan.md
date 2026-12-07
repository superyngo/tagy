# tagy-core M2: the Edit pipeline and three mutating Intents (XML)

Status: Draft — awaiting owner approval

**Goal:** add the **Edit pipeline** (§Edit pipeline) to `tagy-core` and the smallest set of
mutating **Intents** that exercise it end to end, still XML-only: `EditText` (a **Text node**'s
content, including **CDATA**), `RenameTag` (an **Element**'s tag), and `SetAttribute` /
`RemoveAttribute` (an **Element**'s **Attributes**). All three only ever change the *content* of
an existing **Node** — none adds, removes, or reorders a **Node** — which is what keeps this slice
small: **Node** identity (W8) falls out of the existing deterministic, position-based `NodeId`
assignment with no extra bookkeeping, and the spec's full "expected tree" comparison (needed once
an edit can change **Node** count, e.g. insert/delete/move/Wrap/paste) is not needed yet.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Edit pipeline, §The
Session seam, §Node identity, §CDATA, §Lossless round trip, §Testing Decisions. Follows on from
`docs/plan/2026-12-07-tagy-core-m1-plan.md` (M1, done) — read it first; this plan only lists what
changes.

**Terminology:** follows `docs/reference/glossary.md` — **Node**, **Element**, **Leaf node**,
**Text node**, **CDATA**, **Attribute**, **Intent**, **Edit pipeline**, **Session**.

## Not in M2

Left to later plans, each a BACKLOG row of its own once this one is done:

- **Comment** text edit and **Declaration** body edit. Different **Leaf node** kinds, different
  constraints not yet built: a **Comment** edit shares **Remark**'s `--`/nested-comment refusal
  rule; a **Declaration** edit must keep its `<?`/`<!DOCTYPE` delimiters intact. Both are a small
  addition once this plan's mechanism exists, but are not `EditText`.
- Insert/delete **Node**, **Wrap**/**Unwrap**, **Remark**/un-**Remark**, move, copy/cut/paste,
  search/filter. Every one of these can change **Node** count or order, which needs the spec's
  full "expected tree" comparison and new-ID assignment for added/removed **Nodes** — this plan's
  three **Intents** deliberately never do either, so that machinery is not built yet.
- Undo/redo. Clearer to add once there is more than one kind of mutating **Intent** to undo, and
  once insert/delete exist to pressure-test ID preservation across a **Node**-count change.
- **Raw pane**, Apply/Cancel, two-way mapping, **Breadcrumb** — host-facing **Snapshot** fields,
  same deferral M1 already documented.
- **Repair** and XML lenient parsing — still strict-only, same as M1; `Session::load` on a file
  that does not parse strictly is still a hard error.
- The spec's partial reparse ("reparse only the smallest enclosing **Element**"). M2 reparses the
  *whole* document on every **Intent** — simpler, still correct, not yet measured against the 50
  ms **Intent** budget (see "Open questions").
- Per-**Attribute** source spans. `SetAttribute`/`RemoveAttribute` rewrite the **Element**'s whole
  open tag rather than just the touched **Attribute** (see "Open questions").
- Entity encoding/decoding on `EditText` input: the new text is spliced in raw/undecoded, the same
  convention M1's `node.rs` already uses for **Attribute** values — a caller that wants a literal
  `&` or `<` in the result must pass it pre-escaped.
- HTML and Markdown parsers — still XML only.
- A `serde`/wasm wire contract for `Intent`/the new refusal type — lands with `tagy-ffi`, same
  deferral M1 already made for `Intent`/`Snapshot`.
- **Detail panel**, **Breadcrumb**, **Problems** (O2), **Resource requests** (O3) — still
  deferred **Snapshot** fields, unchanged from M1.
- **Front matter** — still N/A, XML has none.

## File structure

```
crates/tagy-core/src/
  tree/
    node.rs       + a source span per editable span: a Leaf's content span (inside its
                    delimiters, not the delimiters themselves), an Element's open-tag name
                    span, close-tag name span (None when self-closing), and whole open-tag
                    span. Internal only — Node is not part of the public API (lib.rs already
                    only re-exports Snapshot/ViewRow/NodeId/Intent/Session/LoadError).
    project.rs    capture each span from the rowan tree's token ranges while walking; no
                  change to the shapes M1 already builds.
  edit.rs         new: the Edit pipeline mechanism. Splices one or more byte-range text
                  replacements into the source, reparses the whole document, projects it
                  again, and returns the new (text, nodes) only if parsing succeeded and the
                  caller's shape check passes; otherwise returns Refusal and the original
                  Session is untouched. No Intent-specific knowledge lives here.
  session.rs      Intent gains EditText(NodeId, String), RenameTag(NodeId, String),
                  SetAttribute(NodeId, String, String), RemoveAttribute(NodeId, String);
                  dispatch returns Result<(), Refusal> (was () in M1); serialize() returns
                  the live text, reflecting every committed edit (no longer the stored-
                  original passthrough M1 used, since M1 never edited anything).
  lib.rs          re-export Refusal alongside the existing public types
crates/tagy-core/tests/
  intents.rs      new: one Session-level test per Intent's success and refusal path, plus a
                  "changed only the targeted span" byte-diff check per success case
  fixtures/       extended only if a file fixture reads more clearly than a fixture built
                  inline in intents.rs (most refusal cases are one-line snippets — inline is
                  likely enough)
```

## Task 1: Node source spans

**Files:** `crates/tagy-core/src/tree/{node.rs,project.rs}`

- [ ] Add the spans listed in "File structure" above to `Node`/`NodeKind` (internal only).
- [ ] `project` captures them from the `rowan` tree's token ranges already available while
      walking; no change to any shape M1's tests already pin.

**Acceptance:** every M1 test still passes unchanged (spans are additive). A new unit test
confirms a Node's content span slices the original source text to exactly that Node's own text
(e.g. a Text node's span, sliced from the loaded document, equals its `content` field).

## Task 2: the Edit pipeline mechanism (`edit.rs`)

**Files:** create `crates/tagy-core/src/edit.rs`

- [ ] A function taking the current source text, one or more `(byte range, replacement text)`
      pairs (ordered, non-overlapping), and a shape check. It splices the replacements, reparses
      the whole result with `syntax::xml::parse`, projects it with `tree::project`, and returns
      `Ok((new_text, new_nodes))` only when parsing succeeded and the check passes; otherwise
      `Err(Refusal)`. Never mutates anything outside its own return value — a refusal leaves the
      caller's Session exactly as it was.
- [ ] `Refusal { message: String }`: one reason string (§Edit pipeline: "refused with a reason"),
      not a typed enum of every failure mode — M2 has too few failure shapes to need one yet.

**Acceptance:** this module has no **Intent** shape of its own to test in isolation (§Testing
Decisions: "a good test drives the Session only") — it is covered entirely by Tasks 3-5's
Session-level tests.

## Task 3: `EditText` Intent (Text/CDATA content only)

**Files:** `crates/tagy-core/src/session.rs`

- [ ] `Intent::EditText(NodeId, String)`: targets a **Text node** (CDATA or not), replaces its
      content span with the given text. A **CDATA** node refuses new text containing `]]>`
      outright (§CDATA — checked before attempting a reparse, since it is always wrong, not a
      separate mechanism from the one refusal rule). Any other result that fails to reparse, or
      reparses into a different shape than expected, is also a `Refusal` (e.g. unescaped `<`/`&`
      changing the document's structure).
- [ ] Targeting a non-Text **Node** (an **Element**, **Comment**, or **Declaration**) is a
      `Refusal`, not a panic.

**Acceptance:** a Session-level test edits a Text node's content and confirms `serialize()`
changed only that span; editing a CDATA node's content to include `]]>` is refused, `serialize()`
unchanged; targeting an Element is refused.

## Task 4: `RenameTag` Intent

**Files:** `crates/tagy-core/src/session.rs`

- [ ] `Intent::RenameTag(NodeId, String)`: targets an **Element**, replaces its open tag's name
      span and (when present) its close tag's name span with the new name; a self-closing
      Element has only the one span. Refused when the Node isn't an Element, or the result does
      not reparse (an invalid XML Name) — no separate name-validity check duplicated outside the
      one reparse-and-compare mechanism.

**Acceptance:** a Session-level test renames a tag and confirms both tag occurrences changed and
nothing else; renaming a self-closing Element touches only its one tag; an invalid new name is
refused, `serialize()` unchanged.

## Task 5: `SetAttribute` / `RemoveAttribute` Intents

**Files:** `crates/tagy-core/src/session.rs`

- [ ] `Intent::SetAttribute(NodeId, String, String)` adds the Attribute when the name is absent,
      edits its value when present. `Intent::RemoveAttribute(NodeId, String)` removes it. Both
      rewrite the Element's *whole* open tag (its name plus every Attribute, each re-serialized as
      `name="value"`) rather than touching only the one Attribute's span — see "Open questions"
      for the tradeoff this accepts.
- [ ] Refused when the Node isn't an Element, or the Attribute name is not a valid XML Name.

**Acceptance:** a Session-level test adds a new Attribute, edits an existing one, and removes one,
each confirming `serialize()` changed only the target Element's open tag and no other bytes; an
invalid Attribute name is refused.

## Task 6: wire the breaking `dispatch`/`serialize` changes

**Files:** `crates/tagy-core/src/{session.rs,lib.rs}`

- [ ] `dispatch` returns `Result<(), Refusal>` (M1's `()` return never needed a refusal path,
      since neither `SelectNode` nor `ToggleCollapse` can fail). Both M1 Intents now always
      return `Ok(())`.
- [ ] `serialize()` returns the Session's live text, reflecting every committed edit.
- [ ] `lib.rs` re-exports `Refusal`.
- [ ] Update every M1 test/example (`examples/smoke.rs`, `tests/roundtrip.rs`) whose `dispatch`
      calls now return a `Result` they must handle.

**Acceptance:** `cargo test -p tagy-core` passes every M1 test, updated only where the `dispatch`
signature changed, not where behavior changed.

## Task 7: tests

**Files:** create `crates/tagy-core/tests/intents.rs`

- [ ] Collect Tasks 3-5's acceptance tests into one file, mirroring `tests/roundtrip.rs`'s shape
      (§Testing Decisions: "drives the Session only").
- [ ] A shared "changed only the targeted span" helper: diff old and new `serialize()` output and
      assert the only differing byte range sits inside the edited Node's (or, for Attribute
      edits, the Element's open-tag) span — a hand-rolled check, not property-based testing
      (§Testing Decisions' "Property-based round trip" group is later work, same as M1).

**Acceptance:** `cargo test -p tagy-core` green; `cargo check -p tagy-core --target
wasm32-unknown-unknown` and `tests/no_fs_gate.rs` still pass unchanged.

## Task 8: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md` (O7 → Done), `docs/reference/ARCHITECTURE.md`,
`docs/plan/README.md`

- [ ] `docs/reference/ARCHITECTURE.md`: add `edit.rs` and the three new Intents to the current-
      state module description.
- [ ] Close O7 in BACKLOG; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [ ] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1's Task 7.

## Build-order rationale

Tasks 1-2 build the shared mechanism every Intent depends on (spans, then splice-reparse-verify),
de-risking it once instead of three times. Tasks 3-5 add one Intent at a time, each independently
testable against the Task 2 mechanism. Task 6 wires the one breaking API change after every Intent
that needs it already exists, so it happens once. Tasks 7-8 are the same gate-and-paperwork shape
as M1's Tasks 6-7.

## Open questions for the owner

- Confirm the M2 cut above — `EditText` (Text/CDATA content only), `RenameTag`,
  `SetAttribute`/`RemoveAttribute` — is the right second slice, versus a smaller one (e.g.
  `EditText` alone) or a larger one (e.g. also `Comment` text edit, or insert/delete Node).
- OK to reparse the *whole* document per Intent instead of the spec's "smallest enclosing Element"
  partial reparse? Simpler and still correct; the 50 ms **Intent** budget is not measured in M2
  either way (M1 never benchmarked `tagy-core`; the O4 spike measured its own spike parser, not
  this crate). Say if the partial-reparse optimization should be pulled into M2 now, or get its
  own BACKLOG row to track separately.
- OK for `SetAttribute`/`RemoveAttribute` to rewrite the Element's whole open tag — losing the
  other Attributes' original quoting/spacing on that one tag — rather than only the touched
  Attribute's span? The narrower per-Attribute-span version is more work and is left for later
  either way; this just confirms the coarser M2 behavior is acceptable to ship meanwhile.
- `dispatch`'s return type changes from M1's `()` to `Result<(), Refusal>`. Nothing outside this
  crate calls it yet, so nothing else breaks — confirm this shape (versus, say, an `Option<Refusal>`
  or a `&Session` query method) is the one to commit to.
