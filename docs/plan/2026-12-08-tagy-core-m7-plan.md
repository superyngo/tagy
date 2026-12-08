# tagy-core M7: Move (up/down) Intent (XML)

Status: Draft

**Goal:** add `Move` (swaps a target Node with its neighbouring sibling, up or down, skipping
hidden whitespace) — the first **reordering** Intent, needing a new `edit.rs` shape function
(Task 1) the same way M5/M6 each needed one, because a swap is the first edit where *two already-
existing Nodes* both change position while keeping both their own ids and content, with whatever
sits between them (typically a whitespace separator) kept exactly as it was.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Move, copy, and
paste (stories 48-56), §Node identity ("A move keeps the Node's ID and its subtree's IDs"), §W7
(whitespace-only Text Nodes with a line break produce no View row — the "hidden whitespace" a
Move skips over). Follows on from `docs/plan/2026-12-08-tagy-core-m6-plan.md` (M6, done) — read
it first; this plan only lists what changes.

**Terminology:** `docs/reference/glossary.md` has no **Move** entry yet — this plan adds one in
the same commit as the code (draft below, confirm in "Open questions"). Otherwise follows the
glossary's existing **Node**, **Element**, **Intent**, **Edit pipeline**, **Extent**.

> **Move** (draft entry): Repositioning a **Node**: up or down, swapping it with its neighbouring
> sibling and skipping hidden whitespace; or into another parent, before, after, or inside a
> target **Node** (not in M7, see below). Keeps the **Node**'s ID and its subtree's IDs.
> _Avoid_: Reorder, drag, reposition.

## A note on copy/cut/paste, found while scoping this plan

Re-reading §Move, copy, and paste: `Copy` is read-only (the host slices `Node.span` out of
`serialize()`'s text itself — no Session mutation, arguably no Intent at all) and `Cut` is
"copy plus delete" (`DeleteNode`, M4, already does the delete half). `Paste` "parses the text as
a fragment in the target parent's context, the same as un-Remark" — which, read against M4's
`InsertNode` (splices caller-given text at a position and reparses the *whole* document, not an
isolated fragment parse), is the same mechanism `InsertNode` already is. So once `Move` ships,
copy/cut/paste may need little or no new core work — likely a BACKLOG row to confirm, not a
reason to pull them into M7 (keeping this plan to the one new mechanism, `Move`).

## Not in M7

Left to later plans, each a BACKLOG row of its own once this one is done:

- **Move into another parent** (story 49, "before, after, or inside a target Node") — a bigger
  extension: `apply_structural` assumes one `parent_path`/`old_range` per edit, but a cross-parent
  move touches *two* parents' children lists in one edit. M7 ships same-parent swap only, the same
  incremental-slice reasoning M4-M6 used (confirm in "Open questions" — this is a bigger jump than
  M4-M6's "single target first", since those were still one-parent edits).
- Re-indentation of a moved Node and the lines inside it (story 50) — Format-adjacent (O2),
  deferred the same way M1-M6 deferred all whitespace rewriting.
- Copy/cut/paste — see the note above; likely cheap once `Move` exists, but not this plan's job.
- Search/filter, **Extent**-aware delete, undo/redo — unchanged deferrals from the M6 plan's
  "Not in M6".

## File structure

```
crates/tagy-core/src/
  edit.rs       New `move_shape` shape check in `splice`, alongside `merge_boundary_text` and
                `wrap_unwrap_boundary`: `old_range` covers exactly two Nodes (the moved Node and
                its swap partner) plus whatever sits between them; `new`'s replacement at that
                position is the same set of Nodes with the two endpoints' *content* swapped and
                everything between them unchanged in place — carries the endpoints' ids (and
                their subtrees') onto their new position, and the untouched middle Nodes' ids
                onto themselves, instead of the default "assign everything in old_range a fresh
                id" (which would wrongly re-id the Node that didn't even move).
  session.rs    Intent gains Move(NodeId, MoveDirection); `MoveDirection { Up, Down }`; dispatch
                arm; `mv` method (`move` is a Rust keyword): finds the target's nearest sibling in
                that direction that is not a hidden-whitespace Text Node (W7), swaps their source
                text while leaving whatever sits between them untouched, through
                `apply_structural`. Refused when the target doesn't exist, or has no such
                neighbor (already the first/last visible sibling).
crates/tagy-core/tests/
  intents.rs    Move success tests (swap two Elements separated by a whitespace Text Node, and
                two Elements with nothing between them) and refusal tests (no visible neighbor in
                that direction, nonexistent id) — an "every moved/swapped/untouched Node kept its
                own id" check, same style as M4-M6's.
```

## Task 1: `move_shape`, a new `splice` shape check

**Files:** `crates/tagy-core/src/edit.rs`

- [ ] Add a helper `is_hidden_whitespace(node) -> bool`: `true` for a plain (non-CDATA) Text Node
      whose content is whitespace-only and contains a line break (W7's exact "produces no View
      row" rule) — reused by `session.rs`'s neighbor search below.
- [ ] `move_shape`: `old_range` covers the moved Node, its swap partner, and everything between
      them (the "skipped" Nodes, typically one whitespace separator). Matches when `new` at that
      position has the same count, its first Node matches one endpoint by content (`carry_ids`),
      its last Node matches the other endpoint, and every Node strictly between matches the old
      "skipped" Nodes by content, same order — carrying every one of their ids onto the matching
      new position. Falls back to `Ok(None)` (deferring to `splice`'s default path) when any of
      that doesn't line up, the same guard `wrap_shape`/the fixed `unwrap_shape` already use.

**Acceptance:** every M4-M6 test still passes unchanged (additive case, tried only when the
plain-delete and Wrap/Unwrap shapes don't already match).

## Task 2: `Move` Intent

**Files:** `crates/tagy-core/src/session.rs`

- [ ] `Intent::Move(NodeId, MoveDirection)`, `MoveDirection { Up, Down }`. Finds the target's
      index and parent; scans outward in the given direction, skipping consecutive
      `is_hidden_whitespace` Nodes, for the nearest sibling that is not one — refused as "no
      Node to swap with" if the scan reaches the start/end of the children list first, or if the
      target itself doesn't exist.
- [ ] On success: splices `old_range` (the two endpoints plus whatever was skipped between them)
      with the same Nodes' own original source text, endpoints swapped, through
      `apply_structural` — an invalid result (e.g. the Source format's content-order rules) is
      caught by the reparse and refused generically, same convention as M5/M6.

**Acceptance:** a Session-level test moves an Element up and down past a whitespace-separated
sibling, and past a directly-adjacent one (no separator); confirms `serialize()` swapped exactly
the two Nodes' text, every Node (including the skipped separator) kept its own id; moving the
first child up, the last child down, or a nonexistent id, is refused with `serialize()` unchanged.

## Task 3: tests

**Files:** `crates/tagy-core/tests/intents.rs`

- [ ] Collect Task 2's acceptance tests into the existing file, same shape as M2-M6's.

**Acceptance:** `cargo test -p tagy-core` green; `cargo check -p tagy-core --target
wasm32-unknown-unknown` and `tests/no_fs_gate.rs` still pass unchanged.

## Task 4: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md` (open and close this plan's row),
`docs/reference/ARCHITECTURE.md`, `docs/plan/README.md`, `docs/reference/glossary.md`

- [ ] `docs/reference/glossary.md`: add the **Move** entry (draft above, confirmed below).
- [ ] `docs/reference/ARCHITECTURE.md`: add `Move`/`MoveDirection` and `move_shape` to the
      current-state module description.
- [ ] Close this plan's BACKLOG row; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [ ] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1-M6's closing tasks.

## Build-order rationale

Task 1 builds the one new mechanism `Move` needs before the Intent depends on it, the same order
M4-M6 used for their own new mechanisms. Task 2 is the one Intent. Task 3-4 are the same
gate-and-paperwork shape as M1-M6's closing tasks.

## Open questions for the owner

- Confirm the M7 cut — same-parent swap (`MoveUp`/`MoveDown`) only, not move into another parent
  — is the right next slice, given it's a bigger jump than M4-M6's single-target-first cuts (this
  is "one parent only", not "one Node only").
- Confirm the **Move** glossary entry text above.
- "Hidden whitespace" to skip is defined as W7's row-hiding rule (whitespace-only Text Node
  containing a line break) — even though `view.rs` doesn't actually hide those rows yet (nothing
  in M1-M6 implemented W7's row-hiding; every Node still gets a View row today). `Move` would be
  the first place this rule has a real effect, ahead of the view layer. OK to implement the rule
  here first, narrowly for `Move`'s own neighbor search, without also wiring up `view.rs`'s
  row-hiding (which is a separate, unscoped change)?
- No upfront validation of the result beyond "does a swap partner exist" — an invalid reorder
  (e.g. one that breaks the Source format's content rules) is caught by the reparse and refused
  generically, the same convention M5/M6 used. Confirm.
- `Move`'s own target being a hidden-whitespace Text Node itself (nothing stops a host from
  addressing one by id, since the view layer doesn't hide it yet) — should that be refused
  outright, or allowed (it would just swap with its own nearest non-whitespace neighbor like
  anything else)? No strong reason to special-case it; proposing: allowed, no extra check.
