# tagy-core M12: Extent — Trailing blank lines for MoveTo

Status: Draft

**Goal:** make `MoveTo` (M11) carry a moved Node's own **Trailing blank lines** to its new
location — the same **Extent** piece M9 gave `DeleteNode`/`Cut` — best-effort: carried when the
destination's insert point isn't already followed by hidden whitespace, silently dropped (not
duplicated, not refused) when it would collide. `mv`'s own `Up`/`Down` Extent-awareness, leading
comments, and **Trailing comment** all stay deferred (see "Not in M12").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), story 74 (already
the basis for M9), §Trailing whitespace and Trailing blank lines. `docs/reference/glossary.md`'s
**Extent** entry already names `Move` alongside delete/cut (added with the O1 spec; unused by
`MoveTo`'s own code until now) — confirmed again in "Open questions". Follows on from
`docs/plan/2026-12-09-tagy-core-m9-plan.md` (M9) and `docs/plan/2026-12-09-tagy-core-m11-plan.md`
(M11, done) — read both first; this plan only lists what changes.

**Terminology:** no new glossary entry — **Extent**, **Trailing blank lines**, and **Move**
already cover this (confirm in "Open questions").

## Why best-effort, not a full carry

`MoveTo`'s removal step can reuse M9's exact widening logic unchanged: if the moved Node's next
sibling is hidden whitespace with a blank-line run, swallow that run the same way `delete_node`
already does, and capture the *widened* span (moved Node + its own blank-line run) as the text to
re-insert at the destination.

The destination side is where a new problem shows up, found while designing this plan (not
while scoping M11 — M11 deliberately stayed Node-only). `MoveTo`'s insertion is always a 0-width
splice (`insert_position`'s `index..index` / `(index+1)..(index+1)` / `len..len`), so nothing
merges across it *unless the inserted text's own tail is adjacent, byte-for-byte, to whatever
sits right after the insert point*. Appending the carried blank-line run does exactly that when:

- `Before`/`Inside`: the Node right after the insert point is the target itself, or (for
  `Inside`) nothing — essentially never hidden whitespace. No collision in practice.
- `After`: the Node right after the insert point is whatever already followed the target —
  which, in ordinary pretty-printed XML, usually *is* hidden whitespace, unless the target is
  the last child. The common case.

When that collision happens, the parser merges the appended blank-run text with the existing
whitespace sibling into one Text Node on reparse. `splice`'s generic path then finds `new`'s
tail Node's content longer than the untouched `old_after` Node it's being matched against by
`carry_ids`, a content mismatch — a Refusal, not silent corruption, but a Refusal on what should
be an ordinary, common move.

Two ways out, both raised with the owner:

- **Best-effort (chosen):** before deciding what to insert, check whether the destination's
  insert point is followed by hidden whitespace; if so, insert the moved Node's bare text only
  (M11's existing behavior — the blank-line run is still swallowed at the source, same cleanup
  `DeleteNode` already gives, it just isn't reproduced at the new site this time). No new
  `splice` shape. Ships `Before`/`Inside` (and the less-common clean `After`) fully carrying the
  run now; the degraded `After` case is no worse than M11 already was.
- **Fully correct:** a new, narrow `splice` shape — the mirror image of `blank_trim_shape` —
  that widens the destination's `old_range` to also consume the colliding whitespace sibling and
  carries *its* id onto the merged (now longer) Text Node, the same "surviving Node, extended"
  convention `blank_trim_shape` already uses in reverse. Matches W16's literal "move... carries
  them" wording in every case, at the cost of a new mechanism in `edit.rs`'s core splice-shape
  matching — the exact kind of new machinery M11 deliberately avoided needing.

The owner chose best-effort for M12; the fully-correct shape is left as its own future BACKLOG
row (see "Not in M12").

## Not in M12

Left to later plans, each a BACKLOG row of its own once this one is done:

- **`mv`'s (`Up`/`Down`) own Extent-awareness** — unchanged from M9's own "Not in M9": a same-
  parent swap keeps everything strictly between its two endpoints untouched by design (M7),
  so giving each endpoint its own Trailing blank lines back means redistributing that shared
  middle text between them, a different (two-sided) problem from `MoveTo`'s one-sided "remove,
  then place" shape.
- **The fully-correct merge-aware "prepend" shape** for `After`'s collision case — see "Why
  best-effort" above.
- **Leading comments** and **Trailing comment** as part of `MoveTo`'s Extent — unchanged from
  M9/M10/M11's own deferrals; needs its own adjacency design (M10's own) ported to `MoveTo`
  separately.
- Re-indentation, search/filter, undo/redo — unchanged deferrals from the M7-M11 plans' "Not in"
  sections.

## File structure

```
crates/tagy-core/src/
  edit.rs       `delete_node`'s own trailing-blank-run widening (the `match siblings.get(index +
                1) { ... }` block, M9) extracted into a shared, pure helper,
                `widen_for_trailing_blank(siblings, text, index, span_end) -> (usize, usize)` —
                returns the widened span end and the one-past-last index the widened removal now
                covers. `delete_node` keeps combining it with its own leading-comment sweep
                (M10, untouched); `move_to`'s own removal step (below) calls it directly, no
                leading-comment sweep. No new `splice` shape — the removal side already matches
                `blank_trim_shape` exactly as `delete_node` does today.
  session.rs    `move_to` grows two checks around its existing two-step shape (M11, unchanged
                otherwise):
                1. Removal: after locating `moved`'s index, call `widen_for_trailing_blank` the
                   same way `delete_node` does; capture both the bare span text (M11's existing
                   `moved_text`) and, when the run exists, the *widened* span text too; splice
                   and reparse using the widened end/old_range (the Extent cleanup always
                   happens at the source, whether or not the destination can carry it).
                2. Insertion: after computing the destination's `(offset, dest_parent_path,
                   dest_old_range)` (`insert_position`, unchanged), look at the destination's own
                   sibling list right at `dest_old_range.end` — if it exists and is hidden
                   whitespace, insert the *bare* text (collision: drop the run); otherwise insert
                   the *widened* text (no collision: carry it). `carry_moved_ids` is unchanged —
                   it only ever touches the one position the moved Node itself landed at; a
                   tagging-along blank-run Text Node (when carried) keeps whatever fresh id
                   `apply_structural`'s default insert path already gives it, since it's newly
                   created content at that site, not a Node whose identity survived (§Node
                   identity) — the same convention a plain `InsertNode` already uses for any
                   trailing whitespace in caller-supplied text.
crates/tagy-core/tests/
  intents.rs    `moves_before/after/inside a target and carries its trailing blank-line run`
                (no collision cases — confirms the run lands right after the moved Node at the
                new site, and the source's own leftover separator is left correctly shortened,
                same shape M9's delete test already locks in); `moves after a target whose own
                following sibling is already hidden whitespace drops the run instead of
                refusing` (the collision case — confirms the move still succeeds, the moved Node
                lands correctly, no run is duplicated or lost in a way that corrupts the
                document); `moves a Node with no trailing blank line at all behaves exactly as
                M11` (regression — confirms `widen_for_trailing_blank` returns the unwidened
                span and nothing new fires).
```

## Build-order rationale

Task 1 extracts and shares the one piece of logic this plan reuses (`widen_for_trailing_blank`)
before the Intent code that depends on it — the same "new mechanism first" order M4-M11 used for
their own new mechanisms, even though this mechanism is only a pure extraction, not new logic.
Task 2 is `move_to`'s own two added checks. Task 3-4 are the same gate-and-paperwork shape as
M1-M11's closing tasks.

## Open questions for the owner

- Confirm the best-effort scope: on a collision, the run is silently dropped (not duplicated, not
  refused) — the same "no strong reason to special-case it" precedent M7 and M11 already used for
  their own hidden-whitespace edge cases (see "Why best-effort" above).
- Confirm `delete_node`'s own widening logic gets refactored into a shared helper (a pure
  extraction — M9/M10's existing tests must keep passing unchanged, confirming no behavior
  changed) rather than duplicating the same ~8-line match block a second time in `move_to`.
- Confirm `mv`'s (`Up`/`Down`) own Extent-awareness and the fully-correct merge-aware "prepend"
  shape both get their own future BACKLOG rows, not folded into M12.
- Confirm no new glossary entries are needed (**Extent**, **Trailing blank lines**, and **Move**
  all already cover this).
