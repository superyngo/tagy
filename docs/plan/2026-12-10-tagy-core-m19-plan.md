# tagy-core M19: Extent — Trailing comment for MoveTo

Status: Done

**Goal:** give `MoveTo` (M11) **Extent**-awareness for **Trailing comment** too — the one Extent
piece M12 (Trailing blank lines) and M13 (leading comments) deliberately left for `MoveTo`, now
that M17 (detection) and M18 (`DeleteNode`/`Cut`) exist. A moved Node's own Trailing comment is
always carried along (M13's "no collision possible" reasoning, restated below); a Trailing
blank-line run right after that comment stays M12's own best-effort carry (dropped, not
duplicated or refused, on the same `After`-collision case M12 already handles). `mv`'s own
Extent-awareness stays later work (see "Not in M19").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), story 54 ("a moved
Node keeps its leading comments and Trailing comment"), §Comments and Remark, §Node identity.
`docs/reference/glossary.md`'s **Extent** entry already names all three pieces; no new entry
needed. Follows on from `docs/plan/2026-12-09-tagy-core-m12-plan.md` (Trailing blank lines for
`MoveTo`) and `-m13-plan.md` (leading comments for `MoveTo`, the always-carry/own-id precedent
this plan mirrors) and `docs/plan/2026-12-10-tagy-core-m18-plan.md` (the `widen_for_trailing_
comment` helper this plan reuses unchanged) — read all three first; this plan only lists what
changes.

**Terminology:** no new glossary entry — **Extent**, **Trailing comment**, and **Move** are
already defined.

## Why always carried, same reasoning as M13's leading comments

M13 needed no collision/drop path for leading comments because a Comment's own markup delimiter
(`<!--`/`-->`) never merges with adjacent plain Text on reparse — the one merge risk M12's
Trailing-blank-lines carry had to guard against (`merge_boundary_text` only ever fires for two
plain Text Nodes meeting). The same fact holds on the trailing side: prepending `MoveTo`'s
moved-Node text with nothing changes, but *appending* a Trailing comment right after the moved
Node's own text at the destination puts a Comment's own delimiter at that boundary, not plain
Text — so it cannot merge with whatever (if anything) already sits at the destination's own
insert point either. The Trailing comment itself is therefore always carried, no destination-side
check needed for it specifically.

What M12 still guards against is unchanged: *after* the carried comment (or after the moved Node
directly, when it has none), a Trailing blank-line run is plain Text, and *its* own tail can still
merge with hidden whitespace already sitting at the destination (the common `After` case). That
check stays exactly as M12 already does it — it just now runs starting from the comment's own end
instead of the moved Node's own end, mirroring M18's `delete_node` composition exactly
(`widen_for_trailing_comment` first, `widen_for_trailing_blank` chained after it).

## Carrying the comment's own id, not a fresh one

Same as M13's leading comments, for the same reason: a Trailing comment is a **Node** with its
own id before the move; `MoveTo` does not create or delete it, only relocates it alongside its
target, so §Node identity requires it keep that id. `carry_moved_ids` (generalized to a
contiguous range already, M13) needs no further change — the captured range this plan hands it
simply grows by one more slot on the trailing side when a comment is carried, the same mechanism,
not a new one. The best-effort blank-line run (when carried) still gets a fresh id, unchanged
from M12 — it is new content at that site, not a surviving Node.

## Not in M19

Left to later plans, each a BACKLOG row of its own once this one is done:

- **`mv`'s (`Up`/`Down`) own Extent-awareness** — unchanged from M9/M12/M13's own restated
  deferral: a same-parent swap keeps everything strictly between its two endpoints untouched by
  design (M7), a different (two-sided) problem from `MoveTo`'s one-sided "remove, then place"
  shape.
- Re-indentation, search/filter, undo/redo — unchanged deferrals from the M7-M18 plans' "Not in"
  sections.

With this plan, `DeleteNode`/`Cut` (M9/M10/M18) and `MoveTo` (M11/M12/M13/M19) both reach full
three-piece Extent-awareness; only `mv` remains.

## File structure

```
crates/tagy-core/src/
  edit.rs    No change — `widen_for_trailing_comment` (M18) is reused as-is; `carry_moved_ids`
             (generalized to a contiguous range, M13) is reused as-is.
  session.rs `move_to`'s removal step grows one call, chained the same way `delete_node` already
             chains it (M18): `widen_for_trailing_comment(siblings, &self.text, src_index,
             moved_node.span.end)` returns `(comment_end, after_comment_index)`; the existing
             `widen_for_trailing_blank` call changes its `index` argument from `src_index` to
             `after_comment_index - 1` and its `span_end` argument from `moved_node.span.end` to
             `comment_end` (identical shift M18 already made in `delete_node`). The captured
             `carried_old` slice (leading comments + moved Node, M13) extends to
             `siblings[leading_start..after_comment_index]` — one more slot on the trailing side
             when a comment is carried, same contiguous-range mechanism, no new shape.
             Text assembly: a new `moved_plus_comment_text = text[moved_node.span.start..
             comment_end]` (bare moved Node text when no comment was swallowed, moved Node plus
             comment when one was) replaces today's bare `moved_text` wherever it feeds the
             insertion side; the existing best-effort blank-run text shifts to read from
             `comment_end..widened_end` instead of `moved_node.span.end..widened_end`. The
             existing collision check (dest sibling at `dest_old_range.end` hidden whitespace?)
             is unchanged — it still only ever gates the blank-run tail; `moved_plus_comment_text`
             is unconditionally part of `tail_text` in both branches.
tests/intents.rs
  New tests (`// --- Extent: Trailing comment for MoveTo (M19) ---`):
  - moves before/after/inside a target and carries its own direct Trailing comment, keeping the
    comment's own id (mirrors M13's leading-comment id test, trailing side)
  - moves a Node with both a Trailing comment and a Trailing blank-line run right after it,
    carrying both together, in Extent's own order
  - moves after a target whose own following sibling is already hidden whitespace: the Trailing
    comment is still carried, only the blank-line run is dropped (the M12 collision case, now
    confirmed to leave the always-carried comment untouched)
  - moves a Node with no Trailing comment at all behaves exactly as M12/M13 (regression)
```

## Build-order rationale

No new `edit.rs` mechanism this time — both helpers this plan needs (`widen_for_trailing_comment`,
the generalized `carry_moved_ids`) already exist from M18/M13. The one task is `move_to`'s own
text-assembly change, then tests, then the same gate-and-paperwork close every milestone has used.

## Open questions for the owner

- Confirm the M19 cut: **Trailing comment** only, for `MoveTo`; `mv`'s own Extent-awareness stays
  its own later plan.
- Confirm the "always carried, no collision possible" reasoning for the comment itself (same as
  M13's leading-comment argument, restated for the trailing side above) before building with no
  drop path for it.
- Confirm the Trailing blank-line run right after a carried comment keeps M12's own best-effort
  drop-on-collision behavior unchanged, now simply chained after the comment instead of after the
  moved Node directly.

## Landed

All three questions above approved as drafted and implemented without change. One finding worth
recording, not a bug: an already-hidden Trailing comment (zero-gap adjacency to its owner, the
only shape `widen_for_trailing_comment` catches) never has a row of its own on either side of a
move, so these tests check it travels correctly via `serialize`/`trailing_comment` rather than
re-deriving an id `row_id` cannot reach — unlike M13's leading-comment tests, which could capture
a pre-move id because a leading comment is never hidden. `tests/intents.rs` gained six cases
(`// --- MoveTo Extent: Trailing comment (M19) ---`): `Before`/`After`/`Inside` carrying a direct
Trailing comment; the comment plus a Trailing blank-line run right after it carried together,
Extent's own order; the comment kept while only the blank-line run drops on the M12 collision
case; a no-Trailing-comment regression. Verification: `cargo test -p tagy-core` 124 passed (118
before this plan); `-- --ignored` passed; `cargo fmt --check` clean; `cargo clippy --all-targets
-- -D warnings` clean; `cargo check --target wasm32-unknown-unknown` clean.

