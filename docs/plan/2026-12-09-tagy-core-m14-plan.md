# tagy-core M14: Extent — Trailing blank lines for Move (Up/Down)

Status: Draft

**Goal:** give `mv` (`Move`'s `Up`/`Down` same-parent swap, M7) its own Extent-awareness for
**Trailing blank lines** — the piece M9 named and deferred as "a different (two-sided) problem
from Delete's one-sided swallow" when it shipped the same piece for `DeleteNode`/`Cut`, and M12
restated when it shipped it for `MoveTo`. Unlike those two Intents (which remove-then-insert, or
remove-only), `mv` swaps two Nodes' spans directly, keeping everything strictly between them
untouched (M7's `move_shape`) — this plan finds that only **one** of the swap's two endpoints
needs new widening, not both (see "Why only one side needs widening"), which keeps the fix to one
new `edit.rs` shape rather than the fully general two-sided redistribution M9/M12 worried about.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md`, §Comments and Remark ("delete,
move, and cut act on its Extent"), story 74 ("a Node's Trailing blank lines to go with it when I
delete, move, or cut it, so the spacing between the remaining Nodes stays as it was").
`docs/reference/glossary.md`'s **Extent** (names **Move** alongside delete/cut), **Trailing blank
lines** ("owned by the preceding Node" — W16, BACKLOG), and **Move** entries already cover this.
Follows on from `docs/plan/2026-12-09-tagy-core-m9-plan.md` (M9, "Not in M9" names this exact gap)
and `docs/plan/2026-12-09-tagy-core-m12-plan.md` (M12, the widen-forward mechanism this plan
reuses) — read both first; this plan only lists what changes.

**Terminology:** no new glossary entry — **Extent**, **Trailing blank lines**, and **Move** already
cover this (confirm in "Open questions").

## Why only one side needs widening

`mv` finds `partner_index` (the nearest sibling in `direction` that is not hidden whitespace),
then swaps `siblings[lo]` and `siblings[hi]` (`lo = min(index, partner_index)`, `hi = max(...)`),
keeping whatever sits strictly between them (`siblings[lo+1..hi]`, always to 1 hidden-whitespace
Node in practice — the parser merges adjacent plain Text, and any visible Node in between would
itself have been the partner, not skipped) physically in place, unchanged. This "middle" gap is
the separator *between* the two swapped Nodes — swapping the pair while leaving it fixed already
keeps the on-screen spacing between them exactly as it was, independent of which one is logically
"first" after the swap. **No new code is needed for this side**: a blank-line run living in
`middle` already travels correctly (it is not stranded by a plain swap).

The actual gap is the *other* side: whatever sits right after `siblings[hi]` (`siblings[hi + 1]`,
entirely outside the swapped range) belongs to `siblings[hi]` (W16: "owned by the preceding
Node"). A plain swap never touches anything outside `start..end`, so that content stays exactly
where it physically was — which, after the swap, is right after `siblings[lo]`'s new content
(since `hi`'s old Node now sits at `lo`'s old position). The sibling that used to own that
spacing has moved to the *front* of the swapped pair, but its own trailing spacing is left behind
attached to whichever Node now occupies its *old* spot — stranded with the wrong neighbor.

This is **independent of `direction`**: it is always `hi` (the larger original index, regardless
of whether it is the Move's own `target` or its `partner`) whose own trailing run needs capturing
— `Up` swaps `target` into the `hi` role, `Down` swaps `partner` into it; either way, exactly one
widen call, on `hi`, covers it. Confirmed against the real Session seam before writing this plan
(`<root><p/>\n<t/>\n\n\n  <x/></root>`, `Move(t, Up)` on unmodified M7 code): the result is
`<root><t/>\n<p/>\n\n\n  <x/></root>` — `t`'s own 2-blank-line run stays stranded after `p`,
confirming the exact gap above, nothing else, not reusable in reverse (the result is otherwise
exactly `move_shape`'s correct swap).

## The fix: one more `widen_for_trailing_blank` call, and one new shape

`mv` already calls `edit::widen_for_trailing_blank` nowhere today — M9/M12 only ever call it from
`delete_node`/`move_to`, both single-target operations. This plan adds the first call from `mv`,
on `hi` (not `lo`): `edit::widen_for_trailing_blank(siblings, text, hi, siblings[hi].span.end)`,
exactly the same helper, same signature, M9/M12 already use. Captures:

- `hi_trail`: the blank-line run right after `siblings[hi]` (empty if none) — travels with `hi`'s
  Node to its new position, right after its own content, fresh id (M12's own convention for a
  carried blank run: "newly created content at that site").
- `hi_remainder`: whatever `widen_for_trailing_blank` leaves behind (the final line/indentation
  leading into whatever originally followed `siblings[hi]`) — stays exactly where it structurally
  belongs (right before whatever was `old_after`), old id carried forward, same convention
  `blank_trim_shape` already uses for its own surviving remainder.

Replacement text, left to right: `hi`'s own core text, `hi_trail` (if any), the unchanged middle,
`lo`'s own core text, `hi_remainder` (if `hi` widened). When `hi` does not widen (the ordinary
case, `trailing_blank_run_len == 0` or no next sibling), this is byte-for-byte what M7's existing
`move_shape` already produces — the new path only fires when there is a genuine blank-line run to
carry.

**The one new wrinkle:** `hi_trail` (fresh whitespace content) lands directly before the
unchanged middle Node, when one exists — both are plain, non-CDATA, hidden-whitespace Text, so
they *merge into one Node on reparse* (unavoidable; two adjacent plain Text spans cannot survive
reparse as separate Nodes). This is forced, not a design choice: whenever `hi` has a genuine
blank-line run **and** `lo`/`hi` are not directly adjacent (the common case — most swaps have an
ordinary one-line separator between them), the merge fires. A new shape function,
`move_trailing_blank_shape` (`edit.rs`, beside `move_shape`), recognizes this on top of `move_shape`'s
existing first/last matching: same first-Node check (`hi`'s own core, carrying `hi`'s old id),
same last-Node check (`lo`'s own core, carrying `lo`'s old id, now checked one position earlier
than `old_middle`'s own last slot since `hi_remainder` may follow it), plus the forced-merge
check at the second slot (carries the *middle* Node's own old id — the "surviving, untouched
neighbor" convention `blank_trim_shape` already established for its own found-during-M9 case) and
a trailing-remainder check at the last slot (carries `hi`'s own former trailing-whitespace
sibling's old id, exactly `blank_trim_shape`'s own match). Falls back to `Ok(None)` — deferring to
`move_shape`'s own existing path — whenever `hi` did not widen, keeping M7's tests passing
unchanged.

## Not in M14

Left to later plans, each a BACKLOG row of its own once this one is done:

- **Leading comments** for `mv`'s own Extent — a genuinely two-sided problem M9/M12 also
  deferred: `partner_index`'s own "nearest *visible* sibling" search already treats a Comment as
  visible, so a target with its own leading comment directly above it can swap with that very
  comment today (M7, unexamined by this plan); fixing this needs widening `index` itself backward
  *before* searching for a partner, likely changing what "nearest visible sibling" means — its own
  design question, not folded in here.
- **Trailing comment**, re-indentation, search/filter, undo/redo — unchanged deferrals from the
  M9-M13 plans' "Not in" sections.

## File structure

```
crates/tagy-core/src/
  edit.rs       New `move_trailing_blank_shape(old_before, old_middle, old_after, new) ->
                Result<Option<Vec<Node>>, String>` beside `move_shape` — same signature shape;
                tries `move_shape`'s own simple (no widen) match first inside `splice`'s dispatch
                (`mv` only calls this widened path when `hi`'s own widen actually fired, so the
                two shapes never compete for the same `old_range`). Reuses `widen_for_trailing_
                blank` (M9/M12, unchanged) and `trailing_blank_run_len` (M9, unchanged) — no new
                helpers besides the one shape function.
crates/tagy-core/src/
  session.rs    `mv`: after finding `lo`/`hi` (unchanged from M7), calls `edit::widen_for_
                trailing_blank(siblings, &self.text, hi, siblings[hi].span.end)`; when it widens,
                builds the four-piece replacement above instead of M7's plain three-piece one, and
                widens `old_range` to `lo..hi_old_range_end`. Otherwise unchanged from M7 (`lo`'s
                own side is never widened — see "Why only one side needs widening").
crates/tagy-core/tests/
  intents.rs    `Move Up`/`Move Down` each carrying the `hi`-side Node's own trailing blank-line
                run across the swap, keeping the surviving middle Node's and the trailing
                remainder's own old ids; a swap with no middle Node at all (`lo`/`hi` directly
                adjacent) carrying the run with no merge needed; the existing M7 fixtures
                (`move_*`) stay green unchanged, confirming the widen only fires on a genuine
                blank-line run.
```

## Build-order rationale

One task builds the new shape function in `edit.rs` before `mv`'s own call site that depends on
it, the same "new mechanism first" order M4-M13 used. A second task is `mv`'s own one new widen
call plus its widened replacement text. Task 3-4 are the same gate-and-paperwork shape as
M1-M13's closing tasks.

## Open questions for the owner

- Confirm the diagnosis in "Why only one side needs widening": `lo`'s own side (facing the
  preserved middle) needs no change; only `hi`'s own trailing side (facing outside the swapped
  range entirely) can strand a blank-line run with the wrong neighbor — confirmed against the
  real Session seam above, not just reasoned about.
- Confirm the forced merge (captured run plus the surviving middle Node, when one exists) carries
  the *middle* Node's own old id, matching `blank_trim_shape`'s own "surviving neighbor" choice —
  not the freshly captured content's identity, since the middle Node was never touched by this
  edit at all.
- Confirm leading comments for `mv`'s own Extent stay a separate, later plan (see "Not in M14") —
  it needs its own answer to "what does 'nearest visible sibling' mean once a target's own
  leading comment is expected to travel with it", which this plan's narrower Trailing-blank-only
  scope does not have to answer.
- Confirm no new glossary entries are needed (**Extent**, **Trailing blank lines**, **Move** all
  already cover this).
