# tagy-core M13: Extent — leading comments for MoveTo

Status: Draft

**Goal:** make `MoveTo` (M11) carry a moved Node's own leading comments to its new location too
— story 54's "a moved Node keeps its leading comments", the same **Extent** piece M10 gave
`DeleteNode`/`Cut`, ported to `MoveTo`'s own removal step. Unlike M12's **Trailing blank lines**
carry, this one needs no best-effort drop path: a **Comment** is markup-delimited (`<!--`/`-->`),
so prepending it at a 0-width insertion point never risks the plain-Text-to-Text merge that
forced M12 into "carry when safe, drop on collision" — it is always carried. Each relocated
comment (and its own hidden-whitespace separator) keeps its own original id, not a fresh one —
`MoveTo` doesn't create or delete it, only relocates it (see "Carrying the comments' own ids").
**Trailing comment**, `mv`'s own Extent-awareness, and re-indentation all stay deferred (see "Not
in M13").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md`, story 54 ("a moved Node keeps its
leading comments and Trailing comment"), §Node identity ("an Intent never changes the ID of a
Node it did not create or delete"). `docs/reference/glossary.md`'s **Extent** entry ("the Node,
its leading comments ..., and its Trailing blank lines") and **Move** entry already cover this.
Follows on from `docs/plan/2026-12-09-tagy-core-m10-plan.md` (M10, leading-comment sweep logic
this plan ports) and `docs/plan/2026-12-09-tagy-core-m12-plan.md` (M12, done; the widen-and-carry
shape this plan mirrors, plus the collision analysis this plan's "Why always carried" answers in
reverse) — read both first; this plan only lists what changes.

**Terminology:** no new glossary entry — **Extent**, leading comments (named inside the
**Extent** entry), **Move**, and the §Node identity principle already cover this (confirm in
"Open questions").

## Why always carried, no best-effort drop needed

M12's `After` case needed a collision check because appending the carried **Trailing blank
lines** text could make its own tail byte-adjacent to hidden whitespace already sitting right
after the 0-width insertion point — two plain Text Nodes merging into one on reparse, which
`splice`'s generic insert path (used whenever `old_range` is empty) cannot reconcile, since
[`merge_boundary_text`] only fires for a non-empty `old_range` (a delete). `edit.rs`'s own doc
comment on `splice` confirms this is the one shape a pure insert has no special-case for.

Prepending leading comments instead puts a **Comment** at the *head* of the inserted text, not
plain Text. A Comment's own `<!--` delimiter never merges with whatever Text sits right before
the insertion point (markup boundaries, not content, separate Nodes) — `merge_boundary_text`'s
own shape (plain Text Node content concatenating into one) simply cannot apply there. So the one
merge risk M12 had to work around does not exist on this side:

- `Before`/`Inside`: already "no collision in practice" per the M12 plan (nothing but the target
  itself, or nothing, follows the insertion point).
- `After`: the *head* of the inserted text is now a Comment (when one is being carried), not the
  moved Node's own bare content — so even the common "target isn't the last child" case M12 had
  to guard has nothing to merge with on this side. (When no leading comment is being carried, the
  head is the moved Node's own content, exactly as M11/M12 already insert it today — no new risk
  added in that case either.)

So `MoveTo`'s leading-comment carry needs no "drop on collision" branch: the captured leading
block is always prepended, in full, at the destination.

## Carrying the comments' own ids, not fresh ones

M12 deliberately gave the carried **Trailing blank lines** Text Node a *fresh* id at the
destination — "newly created content at that site, not a Node whose identity survived", the same
convention a plain `InsertNode`'s own trailing whitespace already uses.

A leading comment is different: it is a **Node** with its own id before the move, the same as the
moved Node itself — §Node identity's rule, "an **Intent** never changes the ID of a **Node** it
did not create or delete", applies to it exactly as it already applies to the moved Node. `MoveTo`
does not create or delete the comment, only relocates it alongside its target — so it keeps its
own id, the same way `Move`'s own `Up`/`Down` swap already keeps every Node's id including the
ones it skips over (M7's `move_shape`). The comment's own hidden-whitespace separator(s) get the
same treatment for consistency (no Node identity reason to single them out, and they produce no
**View row** either way, so the choice has no visible effect one way or the other — carrying them
is simply the simpler rule, "the whole captured leading block carries its own ids").

`edit::carry_moved_ids` (M11) only ever carried one Node's id at one known position. This plan
generalizes it to carry a contiguous slice of old Nodes (the captured leading block, plus the
moved Node itself) onto the matching contiguous range at the destination — the position is still
always known in advance (`insert_position`'s own result), never searched for, same as M11.

## Not in M13

Left to later plans, each a BACKLOG row of its own once this one is done:

- **Trailing comment** as part of `MoveTo`'s Extent — unchanged from M9/M10/M12's own deferrals;
  needs its own parser/projection change (a **Trailing comment** is explicitly "not a Node" per
  the glossary), not just a `splice`/carry change like this plan.
- **`mv`'s (`Up`/`Down`) own Extent-awareness** — unchanged from M9's own "Not in M9", restated in
  M12: a same-parent swap keeps everything strictly between its two endpoints untouched by design
  (M7), so giving each endpoint its own leading comments and Trailing blank lines back means
  redistributing that shared middle text between them, a different (two-sided) problem from
  `MoveTo`'s one-sided "remove, then place" shape.
- Re-indentation ("fit its new siblings' indentation", story 54's third clause), search/filter,
  undo/redo — unchanged deferrals from the M7-M12 plans' "Not in" sections.

## File structure

```
crates/tagy-core/src/
  edit.rs       `delete_node`'s own M10 leading-comment-sweep loop (the `while leading_start >= 2
                { ... }` block) extracted into a shared, pure helper,
                `widen_for_leading_comments(siblings, text, index) -> usize` — returns
                `leading_start`, the one-past-last-swallowed sibling index going backward (`index`
                itself when there is nothing to sweep). `delete_node` keeps combining it with its
                own M9 trailing-run widen exactly as today; `move_to`'s own removal step (below)
                calls it directly.
                `carry_moved_ids` generalized from `(nodes, path_to_one_node, moved: &Node)` to
                `(nodes, parent_path, start: usize, old: &[Node])` — carries `old`'s ids onto
                `nodes`'s sibling range `start..start + old.len()` at `parent_path`, pairwise via
                the existing `carry_ids`. `MoveTo`'s own call site updates to pass the captured
                leading-block-plus-moved-Node slice instead of a single `Node`; behavior for a
                one-Node slice (no leading comments) is unchanged — a pure generalization, M11/
                M12's own tests confirm no change in that case.
  session.rs    `move_to` grows a third step around its existing two (M11/M12, unchanged
                otherwise):
                1. Removal: after locating `moved`'s index, also call
                   `widen_for_leading_comments` (mirrors M12's `widen_for_trailing_blank` call);
                   capture the old sibling slice `leading_start..=src_index` (comments, their
                   separators, and `moved` itself, in order) before splicing; widen the removal's
                   own splice start and `old_range` start to `leading_start` the same way
                   `delete_node` already does.
                2. Insertion: prepend the captured leading block's own source text ahead of the
                   moved Node's bare text, unconditionally (see "Why always carried" — no
                   destination-side check needed for this side, unlike M12's trailing-run check,
                   which stays exactly as it is).
                3. `carry_moved_ids`'s one call site passes the captured leading-block-plus-moved
                   slice and the destination's own start index (`insert_position`'s
                   `dest_old_range.start` — the same index as before; the leading block, when
                   present, now simply occupies the front of the inserted range instead of the
                   moved Node always being first).
crates/tagy-core/tests/
  intents.rs    `moves before/after/inside a target and carries its one leading comment, keeping
                the comment's own id`; `moves and carries a stack of two leading comments, keeping
                both their own ids and their separator's`; `moves a Node with both a leading
                comment and a trailing blank-line run, carrying both together`; `moves to the very
                front of a destination parent with a leading comment attached, confirming no
                issue inserting at index 0`; `moves a Node with no leading comment at all behaves
                exactly as M12` (regression).
```

## Build-order rationale

Task 1 extracts and generalizes the two pieces of mechanism this plan reuses
(`widen_for_leading_comments`, the generalized `carry_moved_ids`) before the Intent code that
depends on them — the same "new mechanism first" order M4-M12 used, even though the first is a
pure extraction and the second is a pure generalization (M9/M10/M11/M12's own existing tests must
keep passing unchanged, confirming neither changed behavior). Task 2 is `move_to`'s own one added
step plus its updated `carry_moved_ids` call. Task 3-4 are the same gate-and-paperwork shape as
M1-M12's closing tasks.

## Open questions for the owner

- Confirm carried leading comments (and their separators) keep their own original ids, not fresh
  ones — per §Node identity's "never changes the ID of a Node it did not create or delete" — in
  contrast with M12's trailing-run Text, which deliberately gets a fresh id (see "Carrying the
  comments' own ids" for why the two differ).
- Confirm the "always carried, no collision possible" reasoning (a Comment's own markup
  delimiter blocks the plain-Text-to-Text merge that forced M12's best-effort) before building
  with no drop path at all — if this reasoning has a gap the tests don't catch, the owner should
  know no fallback exists before the fact, not discover it after.
- Confirm `delete_node`'s own leading-comment sweep gets refactored into a shared helper (a pure
  extraction, M10's existing tests must keep passing unchanged) and `carry_moved_ids` gets
  generalized to a range (a pure generalization, M11/M12's existing tests must keep passing
  unchanged) rather than duplicating either a second time.
- Confirm Trailing comment, `mv`'s own Extent-awareness, and re-indentation all get their own
  future BACKLOG rows, not folded into M13.
