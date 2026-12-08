# tagy-core M5: Wrap and Unwrap Intents (XML)

Status: Done

**Goal:** add `Wrap` (puts a new Element, with a caller-given tag, around one target Node) and
`Unwrap` (removes a target Element, keeping its children in place) — the next two **Intents**
that change **Node** count or order, reusing M4's structural-replace mechanism exactly as M3
reused M2's `edit.rs` unchanged, with one targeted extension (Task 1) where Wrap/Unwrap need
something M4 never did: carrying a Node's id through a shape change *inside* the touched range,
not just before/after it.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Wrap and Unwrap
user stories (34-42), §Edit pipeline, §The Session seam ("Wrap (one Node or adjacent siblings,
with a tag); Unwrap"), §Node identity (W8). Follows on from
`docs/plan/2026-12-07-tagy-core-m4-plan.md` (M4, done) — read it first; this plan only lists what
changes.

**Terminology:** follows `docs/reference/glossary.md` — **Wrap**, **Unwrap**, **Element**,
**Node**, **Intent**, **Edit pipeline**. Both terms already exist (decided 2026-11-27, W6); no new
glossary entry needed.

## Not in M5

Left to later plans, each a BACKLOG row of its own once this one is done:

- **Wrap** of adjacent sibling Nodes (story 35: "wrap several adjacent sibling Nodes in one new
  Element") — M5 ships single-target Wrap only, the same incremental-slice reasoning M4 used for
  `InsertNode`/`DeleteNode` before Extent. Multi-sibling Wrap is a BACKLOG row of its own.
- Automatic **Wrap** triggered by adding an **Attribute** to a **Text node** (story 36) — needs
  the **Detail panel**'s attribute-add UI path; `SetAttribute` only targets Elements today, so
  there is no call site yet that could trigger it.
- **Wrap** tag pre-fill per **Source format**/**Dialect** (HTML `span`, generic XML empty, a
  Dialect's own default) — a host/UI concern, not the core's. The core's `Wrap` Intent just takes
  a caller-given tag string, like every other Intent takes caller-given text or a caller-given
  position.
- Markdown's "automatic Wrap is refused" rule (story 41) — moot; tagy-core has no Markdown parser
  yet (XML only, same scope boundary M1-M4 kept).
- A "parse a fragment in isolation" step. Like `InsertNode`, `Wrap`'s new markup (`<tag>` plus the
  target's own existing source text plus `</tag>`) is spliced straight into the document and
  reparsed in place — it works because the fragment is always built from text already in the
  document. **Unwrap** needs no new parsing at all: it only removes the wrapping tags' own text.
- Indentation/whitespace for a newly wrapped Element (story 47's "copies its siblings'
  indentation") — Format-adjacent (O2), deferred the same way M1-M4 deferred all whitespace
  rewriting.
- Undo/redo. Same reasoning M2-M4 gave.
- `Remark`/un-`Remark`, move, copy/cut/paste, search/filter, **Extent**-aware delete — unchanged
  deferrals from the M4 plan's "Not in M4".

## File structure

```
crates/tagy-core/src/
  edit.rs       `splice` (M4) gains a second special case, alongside `merge_boundary_text`: a
                Wrap-shaped or Unwrap-shaped replacement carries ids *within* the touched range,
                not only before/after it.
                - Wrap shape: `old_range` is exactly one Node; its replacement in the new tree is
                  exactly one Element with exactly one child; that child matches the old Node by
                  content (the same content check `carry_ids` already does) — the child carries
                  the old Node's id (recursively, into its own descendants), the wrapper Element
                  gets a fresh one.
                - Unwrap shape: `old_range` is exactly one Element; its replacement in the new
                  tree is exactly that Element's children, matched one-for-one by content — each
                  carries its old id; the removed Element's own id is simply never reused.
                - Neither shape matching falls back to M4's existing "assign everything in the
                  touched range a fresh id" behavior — unchanged for InsertNode/DeleteNode.
  session.rs    Intent gains Wrap(NodeId, String), Unwrap(NodeId); dispatch arms; `wrap`/`unwrap`
                methods, built the same way `insert_node`/`delete_node` are: compute the target's
                own index and parent_path via `edit::locate`, build the replacement text, call
                `edit::apply_structural`.
crates/tagy-core/tests/
  intents.rs    Wrap/Unwrap success and refusal tests, plus an "id survived through the shape
                change" check for both the wrapped child and each unwrapped child — the new case
                Tasks 3-4's helper (M4's "every untouched Node kept its id") doesn't cover, since
                here the *target itself* survives under a new parent, not untouched.
```

## Task 1: extend `splice`'s id-carry to a shape change inside the touched range

**Files:** `crates/tagy-core/src/edit.rs`

- [x] Add a Wrap-shape and an Unwrap-shape check to `splice`, parallel to and alongside
      `merge_boundary_text` — tried before falling back to "assign everything in the touched
      range a fresh id", same order `merge_boundary_text` already uses relative to the normal
      path.
- [x] Wrap shape: carry the old target's id onto the new wrapper's single matching child,
      recursively (reusing `carry_ids`); the wrapper Element itself gets a fresh id from
      `next_id`.
- [x] Unwrap shape: carry the old Element's children's ids onto their matching new-tree
      counterparts, one-for-one, recursively; the old Element's own id is dropped. Extended
      during implementation, with owner approval: hoisting a child next to the Element's own
      former neighbor can newly put two plain Text Nodes side by side, which the reparse merges
      into one — `unwrap_shape` carries that merge too, at either (or both) edges, rather than
      refusing it (same lossless-merge rule as `merge_boundary_text`).
- [x] Anything that matches neither shape (including a Wrap/Unwrap that also changed the target's
      own content, not just its wrapping) keeps M4's existing fresh-id fallback — conservative by
      default, same as today.

**Acceptance:** every M4 test still passes unchanged (additive case, tried only when the plain
delete/insert shapes don't already match). No new unit test at this layer — covered by Tasks 2-3's
Session-level tests, same as M4's Task 2.

## Task 2: `Wrap` Intent

**Files:** `crates/tagy-core/src/session.rs`, `crates/tagy-core/src/lib.rs` (if a new public type
is needed — none expected, `Wrap` only adds a `String` tag parameter)

- [x] `Intent::Wrap(NodeId, String)`: replaces the target's own whole span (`Node.span`, M4) with
      `<tag>` + the target's original source text (sliced from that same span) + `</tag>`.
      Runs through `apply_structural` exactly like `DeleteNode`: `parent_path`/`old_range` are the
      target's own index, computed the same way.
- [x] Refused when the target does not exist, or the result does not reparse into a clean
      replacement at that one point (an invalid tag Name is caught by the reparse and refused
      generically, the same convention `RenameTag` already uses — no upfront Name validation).

**Acceptance:** a Session-level test wraps a target Node (Leaf and Element both) in a new Element
and confirms `serialize()` gained exactly the two new tags, the target kept its id as the new
wrapper's child, and the new wrapper Element got an id never seen before; wrapping a nonexistent
id, or with an unparseable tag, is refused with `serialize()` unchanged.

## Task 3: `Unwrap` Intent

**Files:** `crates/tagy-core/src/session.rs`

- [x] `Intent::Unwrap(NodeId)`: replaces the target's whole span with the concatenation of its
      children's own source text, in order (empty string when it has no children — the Element
      simply disappears). Runs through `apply_structural`: the target's own index in its parent's
      children list is replaced by however many children it had.
- [x] Refused when the target does not exist, is not an Element (a Leaf node has nothing to
      unwrap), or sits at the top level (unwrapping it would leave the document without exactly
      one root Element — the same blanket rule `DeleteNode` already applies to the sole root
      Element, see "Open questions").

**Acceptance:** a Session-level test unwraps an Element with children and confirms `serialize()`
lost exactly its open/close tags, every child kept its id, and the unwrapped Element's own id is
never reused; unwrapping a nonexistent id, a Leaf node, or a top-level Element is refused with
`serialize()` unchanged.

## Task 4: tests

**Files:** `crates/tagy-core/tests/intents.rs`

- [x] Collect Tasks 2-3's acceptance tests into the existing file, same shape as M2-M4's.
- [x] A shared "id survived under its new parent/position" helper, next to M4's "every untouched
      Node kept its id" one — in practice the same `row_id`/`all_ids` helpers M4 already uses,
      asserted inline per test (M4 never needed a separate function either).

**Acceptance:** `cargo test -p tagy-core` green; `cargo check -p tagy-core --target
wasm32-unknown-unknown` and `tests/no_fs_gate.rs` still pass unchanged.

## Task 5: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md` (open and close this plan's row),
`docs/reference/ARCHITECTURE.md`, `docs/plan/README.md`

- [x] `docs/reference/ARCHITECTURE.md`: add the two new Intents and `splice`'s Wrap/Unwrap id-carry
      case to the current-state module description.
- [x] Close this plan's BACKLOG row; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [x] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1-M4's closing tasks.

## Build-order rationale

Task 1 extends the one mechanism both Intents need, de-risking the only genuinely new idea in
this plan before either Intent depends on it — the same order M4 used for its own mechanism task.
Tasks 2-3 add one Intent at a time, each independently testable against Task 1. Task 4-5 are the
same gate-and-paperwork shape as M1-M4's closing tasks.

## Open questions for the owner

- Confirm the M5 cut above — `Wrap` (single target Node only, not adjacent siblings) and
  `Unwrap` — is the right next slice, versus pulling adjacent-sibling `Wrap` in now too.
- `Unwrap` refuses any top-level target outright (same blanket shape as `DeleteNode`'s existing
  "only root Element" refusal), rather than the finer-grained rule of allowing it when the result
  would still leave exactly one root Element. OK to ship the blanket refusal?
- `Unwrap` on a Leaf node is refused outright (nothing to unwrap) — agreed?
- `Wrap`'s tag name gets no upfront validation; an invalid Name is only caught by the reparse and
  refused generically, same convention as `RenameTag`. OK to keep that convention here too?
- Task 1's id-carry extension is scoped to exactly the two shapes `Wrap`/`Unwrap` produce (one
  Element wrapping one old Node; one Element's children replacing it) — not a general recursive
  diff that would also match other, coincidentally similar-shaped edits. Confirm this narrow
  scope (matching the M4 plan's `merge_boundary_text` precedent) is right, versus something more
  general now.
