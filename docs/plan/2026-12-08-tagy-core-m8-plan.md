# tagy-core M8: Copy and Cut (XML)

Status: Draft

**Goal:** add `Copy` (returns a target Node's own source text) and `Cut` (`Copy` then
`DeleteNode`) — the two pieces of §Move, copy, and paste that are genuinely new work. `Paste`
turns out to need none: it is the same "splice caller-given text in at a position, reparse"
mechanism `InsertNode` (M4) already is (see the M7 plan's note, repeated below). This plan's only
new code is two small `Session` methods.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Move, copy, and
paste (stories 51-54). Follows on from `docs/plan/2026-12-08-tagy-core-m7-plan.md` (M7, done) —
read it first, especially its "A note on copy/cut/paste" section, which this plan acts on.

**Terminology:** no new glossary entry proposed — **Copy**, **Cut**, **Paste** are ordinary
English words used the same way **Insert** and **Delete** already are, neither of which has an
entry either (confirm in "Open questions"). Otherwise follows the glossary's existing **Node**,
**Extent**, **Intent**, **Session**.

## Why Copy/Cut don't fit `dispatch`

Every existing Intent goes through `Session::dispatch(&mut self, intent: Intent) -> Result<(),
Refusal>` — a uniform "mutate or refuse" shape. `Copy` returns text and mutates nothing; `Cut`
mutates and returns text. Neither fits `dispatch`'s signature without forcing the return value
through a side channel (e.g. a `last_cut_text()` getter, read back after dispatching). This plan
proposes the plainer shape instead: `Copy`/`Cut` are `pub fn`s on `Session` directly, returning
`Result<String, Refusal>`, sitting next to `serialize()` (also a plain method, not an Intent) —
not `Intent` variants, not routed through `dispatch` (confirm in "Open questions").

## Not in M8

Left to later plans, each a BACKLOG row of its own once this one is done:

- **Paste** itself — no new code; `InsertNode` (M4) already is it. This plan documents the
  mapping (ARCHITECTURE.md, Task 2) but ships nothing new for it.
- **Extent**-aware `Copy`/`Cut`/`Delete`/`Move` (leading comments, **Trailing comment**,
  **Trailing blank lines** travelling with the Node) — `Copy`/`Cut` stay Node-only here, the same
  scope `DeleteNode` (M4) and `Move` (M7) already settled for; Extent support is unscoped new
  work, deferred the same way M4's plan deferred it.
- **Move into another parent**, search/filter, undo/redo — unchanged deferrals from the M7 plan's
  "Not in M7".

## File structure

```
crates/tagy-core/src/
  session.rs    Two new plain methods, not Intent variants: `copy(&self, target: NodeId) ->
                Result<String, Refusal>` (the target's own `Node.span` sliced out of `self.text`)
                and `cut(&mut self, target: NodeId) -> Result<String, Refusal>` (`copy` then the
                existing `delete_node`, returning the copied text only on a successful delete —
                a refused delete, e.g. the document's only root Element, leaves the document
                untouched, same refusal `DeleteNode` already gives).
crates/tagy-core/tests/
  intents.rs    Copy success/refusal (nonexistent id); Cut success (text returned, Node gone,
                every other Node kept its own id, same check style as `DeleteNode`'s existing
                test) and refusal (nonexistent id; the document's only root Element — confirms
                the document is unchanged, not partially cut).
```

## Task 1: `copy`/`cut` methods

**Files:** `crates/tagy-core/src/session.rs`

- [ ] `pub fn copy(&self, target: NodeId) -> Result<String, Refusal>`: `find` the target, refused
      as "no such Node" if absent, else `self.text[node.span.clone()].to_string()`.
- [ ] `pub fn cut(&mut self, target: NodeId) -> Result<String, Refusal>`: calls `self.copy(target)`
      first (propagating its refusal unchanged), then `self.delete_node(target)` (propagating
      *its* refusal unchanged, document untouched since `copy` never mutates), returning the
      copied text only once both succeed.

**Acceptance:** `copy` returns exactly the target's own source text and never changes
`serialize()`'s output; `cut` returns that same text and removes exactly that Node, every other
Node (including the deleted Node's former siblings) keeping its own id; both refuse a nonexistent
id; `cut` additionally refuses (document unchanged) under `delete_node`'s existing "only root
Element" rule.

## Task 2: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md` (open and close this plan's row),
`docs/reference/ARCHITECTURE.md`, `docs/plan/README.md`

- [ ] `docs/reference/ARCHITECTURE.md`: document `copy`/`cut` as plain `Session` methods (not
      Intents) in the Session seam description, and add one line noting `Paste` is `InsertNode`
      under a different name — no new mechanism.
- [ ] Close this plan's BACKLOG row; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [ ] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1-M7's closing tasks.

## Task 3: tests

**Files:** `crates/tagy-core/tests/intents.rs`

- [ ] Collect Task 1's acceptance tests into the existing file, same shape as M2-M7's.

**Acceptance:** `cargo test -p tagy-core` green; `cargo check -p tagy-core --target
wasm32-unknown-unknown` and `tests/no_fs_gate.rs` still pass unchanged.

## Build-order rationale

Task 1 is the one new mechanism (two small methods, no new `edit.rs` shape — both reuse
`Node.span` and the existing `delete_node`, nothing structural changes). Task 2-3 are the same
gate-and-paperwork shape as M1-M7's closing tasks, reordered only because there is no new
`splice` shape this time to build before the Intent that depends on it.

## Open questions for the owner

- Confirm `Copy`/`Cut` as plain `Session` methods (`Result<String, Refusal>`), not `Intent`
  variants routed through `dispatch` — see "Why Copy/Cut don't fit `dispatch`" above.
- Confirm Node-only scope (no **Extent**) for both, matching `DeleteNode`/`Move`'s existing limit.
- Confirm no new glossary entries — **Copy**/**Cut**/**Paste** stay undocumented terms the same
  way **Insert**/**Delete** already are.
- Confirm `Paste` ships no new code this milestone (documentation only, mapping it onto the
  existing `InsertNode` Intent).
