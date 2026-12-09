# tagy-core M11: Move into another parent (XML)

Status: Draft

**Goal:** add `MoveTo` — the Move gap M7 deferred: repositioning a Node before, after, or inside
*any* target Node, not just swapping with a same-parent neighbor. Story 53. Reuses M4's two
existing mechanisms (`DeleteNode`'s removal, `InsertNode`'s placement-by-`InsertPosition`) as two
sequential internal edits instead of inventing a new dual-parent `splice` shape — the one new
piece is a tiny post-insert step that swaps the freshly-inserted subtree's brand-new ids for the
moved Node's own old ones (§Node identity: "A move keeps the Node's ID and its subtree's IDs").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Move, copy, and
paste (story 53, "move a Node into another parent, so that I can restructure the document";
"Move into another parent places it before, after, or inside a target Node"), §Node identity ("A
move keeps the Node's ID and its subtree's IDs"). Follows on from
`docs/plan/2026-12-08-tagy-core-m7-plan.md` (M7, done) — read it first, especially its own "Not
in M7" citing this exact gap; this plan only lists what changes.

**Terminology:** no new glossary entry — `docs/reference/glossary.md`'s **Move** entry already
names this shape in full ("or into another parent, before, after, or inside a target Node"),
written ahead of the code back in M7; this plan is the code that fulfills the rest of it, the
same pattern M9/M10 used for **Extent**.

## Why two sequential edits instead of one new dual-parent mechanism

M7's own "Not in M7" assumed this needs a new `splice` shape that touches *two* parents' children
lists in one edit (`apply_structural`/`structural_replace` take exactly one `parent_path`/
`old_range`). Re-reading `edit.rs` while scoping this plan found a cheaper path:

- Removing a Node from its old parent is **already** `DeleteNode`'s own mechanism (M4, Node-only
  — this plan does not pull in M9/M10's Extent sweep; see "Not in M11"): one `apply_structural`
  call, reparse, done, ids elsewhere already proven correct.
- Placing text at a target's Before/After/Inside position is **already** `InsertNode`'s own
  mechanism (M4): a second, independent `apply_structural` call against the *already-updated*
  document (recomputing the target's path and the destination offset against it — this is a
  plain `locate` lookup by id, so it does not matter whether the target was pushed to a different
  index by the removal, or even sits in the very same parent the Node was removed from; same-
  parent arbitrary reordering, which M7 did not have either, falls out of this for free).
- Doing these as two sequential internal edits, not one combined text splice, means neither half
  needs a new shape-matching mechanism: `DeleteNode`'s removal and `InsertNode`'s insertion are
  both already fully solved and tested. The only gap: `InsertNode`'s own path (`splice`'s default
  case) gives newly-created content **fresh** ids, but a moved Node keeps its own. A small new
  step, `carry_moved_ids`, walks straight to the just-inserted position (a known path, not a
  search) and swaps in the moved Node's old ids (recursively, its whole subtree) via the existing
  `carry_ids` helper — the one genuinely new piece of code this plan adds.
- Both internal edits build their results into local variables first; `self.text`/`self.nodes`
  are only assigned once both succeed, so a refusal at either step (e.g. an invalid Inside
  target) leaves the document exactly as it was, same contract every Intent already has.

The tradeoff, named for the owner to confirm: this reparses the whole document twice per
`MoveTo` instead of once — more of the same "whole-document reparse, not yet measured against
the 50 ms budget" debt M2's own doc comment already carries, not a new regression class.

## Not in M11

Left to later plans, each a BACKLOG row of its own once this one is done:

- **`Move`'s own Extent-awareness** (leading comments, Trailing comment, Trailing blank lines
  travelling with a moved Node) — unchanged from M9/M10's own "Not in" sections; `MoveTo` is
  Node-only, same scope `Move`'s existing `Up`/`Down` already has. Confirmed while scoping this
  plan: `Move`'s neighbor search doesn't skip a Comment today either (only hidden whitespace), so
  a Node with a leading comment can already be swapped *with* its own comment by `Up`/`Down` — a
  pre-existing gap `MoveTo` does not fix or worsen, noted for whoever picks up that plan.
- **Trailing comment** as part of Extent — needs a parser/projection change, not a `splice`
  shape; unchanged from M9/M10.
- Re-indentation of a moved Node and the lines inside it (story 50) — Format-adjacent (O2),
  deferred the same way M1-M10 deferred all whitespace rewriting.
- Search/filter, undo/redo — unchanged deferrals from the M7-M10 plans' "Not in" sections.

## File structure

```
crates/tagy-core/src/
  edit.rs       New `carry_moved_ids(nodes, path, moved) -> Result<Vec<Node>, String>`
                (`pub(crate)`, beside `carry_ids`): walks `path` (the known position of the
                Node `apply_structural`'s plain-insert default just gave fresh ids) and replaces
                that one Node with `carry_ids(moved, &that_node)` — the moved Node's own ids
                (recursively, its whole subtree) in place of the fresh ones, leaving every other
                Node on the path (and off it) untouched. Falls through as a normal `Err` (mapped
                to a generic Refusal) if the reinserted content's shape doesn't actually match
                `moved` by content — not expected since the inserted text is `moved`'s own
                original source text verbatim, but the same defensive convention `carry_ids`'s
                other callers already use.
  session.rs    `Intent::MoveTo(NodeId, NodeId, InsertPosition)` (moved Node, target Node,
                placement — reuses `InsertPosition` as-is, same three variants `InsertNode`
                already has). `move_to` method:
                1. Locates both ids; refused if either doesn't exist, if they're the same id, or
                   if the target's path has the moved Node's own path as a prefix (moving a Node
                   into itself or its own descendant).
                2. The same "cannot delete/move the document's only root Element" guard
                   `delete_node` already has, checked before touching the document.
                3. Removes the moved Node through `apply_structural`, same call shape
                   `delete_node` uses for a Node-only delete (no Extent sweep, see "Not in M11").
                4. Re-locates the target by id in the post-removal tree (robust to any index
                   shift the removal caused, including inside the *same* parent) and computes
                   the destination offset/parent_path/index with the exact same `match position`
                   arms `insert_node` already has.
                5. Inserts the moved Node's own original source text (captured before step 3)
                   at that position through `apply_structural`, same call shape `insert_node`
                   uses.
                6. `carry_moved_ids` swaps the newly-inserted subtree's fresh ids for the moved
                   Node's own old ones at the known inserted path.
                Only on every step's success are `self.text`/`self.nodes` updated.
tests/intents.rs
  New tests:
  - moves a Node from one parent into another, Before/After/Inside, each confirming the moved
    Node (and a nested child, to confirm the whole subtree) keeps its own id, and every other
    Node (both former siblings and new siblings) keeps its own
  - same-parent, non-adjacent reorder (the free generalization beyond M7's adjacent-only swap)
  - refusals: nonexistent moved id, nonexistent target id, moved == target, target is the moved
    Node's own descendant, Inside a self-closing Element, moving the document's only root Element
    — each confirms `serialize()` is unchanged
```

**Acceptance:** every M2-M10 test still passes unchanged (purely additive: a new Intent variant,
a new session method, one new `pub(crate)` `edit.rs` helper); `cargo test -p tagy-core`,
`cargo clippy -p tagy-core --all-targets -- -D warnings`, `cargo fmt -p tagy-core` (check clean),
`cargo check -p tagy-core --target wasm32-unknown-unknown` all green.

## Docs to update once this lands

`CHANGELOG.md`, `docs/plan/BACKLOG.md` (open and close this plan's row),
`docs/reference/ARCHITECTURE.md`, `docs/plan/README.md` — same closing mechanics as M1-M10's.

## Build-order rationale

`carry_moved_ids` first (the one new, tiny mechanism), then `MoveTo` itself (which depends on
it, plus the already-existing `DeleteNode`/`InsertNode` machinery it reuses twice), then tests,
then the same gate-and-paperwork close every milestone has used.

## Open questions for the owner

- Confirm the M11 cut: **Move into another parent**, Node-only (no Extent), is the right next
  slice over **`Move`'s own Extent-awareness** (the other gap M9/M10 kept deferring) — this is
  the choice already made via the approval form before this plan was written; restated here for
  the record.
- Confirm the Intent shape: a brand-new `Intent::MoveTo(NodeId, NodeId, InsertPosition)`,
  leaving `Move`/`MoveDirection` completely untouched — rather than folding this into `Move` by
  adding a third `MoveDirection` variant like `To(NodeId, InsertPosition)`. Recommending the new
  Intent: `MoveDirection`'s own doc comment ("which neighbouring sibling") and shape (`Up`/`Down`
  carry no data) don't fit a third variant carrying two extra fields cleanly, and keeping `Move`
  untouched avoids touching its existing tests/doc comments at all (purely additive, like every
  milestone's own Intent so far).
- Confirm doing this as **two sequential internal edits** (reparsing the whole document twice)
  rather than investing in a true dual-parent `splice` shape for one combined edit — see "Why
  two sequential edits" above. The result is the same either way; this is cheaper to build and
  reuses two already-proven mechanisms, at the cost of reparsing twice.
- Confirm the cycle check (target cannot be the moved Node itself or any of its own descendants)
  is the only structural refusal needed beyond the existing "only root Element" and
  Inside-requires-an-Element-with-a-close-tag rules `DeleteNode`/`InsertNode` already enforce.
  One known edge case, flagged rather than guarded against (same "no strong reason to
  special-case it" precedent M7's own "Open questions" used for a hidden-whitespace Move target):
  if the target happens to be a hidden-whitespace Text Node that merges away
  (`merge_boundary_text`) as a side effect of the moved Node's own removal, re-locating it by id
  afterward fails and the whole `MoveTo` is refused generically ("no such Node") — not treated as
  a success or given its own message.
