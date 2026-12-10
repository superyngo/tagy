# tagy-core M18: Extent — Trailing comment for Delete and Cut

Status: Done

**Goal:** give `DeleteNode` (and `Cut`, which already calls it) **Extent**-awareness for
**Trailing comment** too — swallowing a target's own Trailing comment, already detectable via
M17's `edit::is_trailing_comment`, along with the Node when it is deleted, the same way M9
(**Trailing blank lines**) and M10 (leading comments) already swallow the other two Extent
pieces. `MoveTo`'s and `mv`'s own Extent-awareness for Trailing comment stay later work (see
"Not in M18").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Comments and
Remark ("delete, move, and cut act on its Extent (the Node, its leading comments, its Trailing
comment, and its Trailing blank lines)"), story 29 (Trailing comment shown in the Detail panel),
story 54 (a moved Node keeps its leading comments and Trailing comment). `docs/reference/
glossary.md`'s **Extent** entry already names all three pieces; no new entry needed. Follows on
from `docs/plan/2026-12-09-tagy-core-m9-plan.md`/`-m10-plan.md` (Delete/Cut's own Extent pattern)
and `docs/plan/2026-12-10-tagy-core-m17-plan.md` (the `is_trailing_comment` detection this plan
reuses) — read all three first; this plan only lists what changes.

**Terminology:** no new glossary entry — **Extent** and **Trailing comment** are already
defined.

## Why this is only one slice (again)

Each Extent piece has landed as its own small plan per operation because the three operations'
removal/splice call sites already diverged across M9/M12/M14 (Trailing blank lines) and
M10/M13/M15 (leading comments) — `DeleteNode`/`Cut` share one call site (`delete_node`), `MoveTo`
has its own (M12/M13), `mv`'s swap has its own again (M14/M15). Trailing comment is the one
Extent piece none of the three have yet; shipping it for `DeleteNode`/`Cut` first keeps this plan
to the no-new-concept slice M9/M10 already used, and keeps `MoveTo`/`mv` as their own later plans
exactly like M12/M13 and M14/M15 followed M9/M10.

Detection itself needs no new work: M17's `is_trailing_comment(siblings, index, text)` already
answers "is `siblings[index]` a Comment trailing whatever is at `index - 1`" — this plan only
adds the one new composition that widens a delete's own removal range with it, mirroring
`widen_for_trailing_blank`'s existing shape almost exactly.

## Not in M18

Left to later plans, each a BACKLOG row of its own once this one is done:

- **`MoveTo`'s own Trailing-comment Extent-awareness** — its own plan, following the M12/M13
  shape (a different removal call site).
- **`mv`'s own Trailing-comment Extent-awareness** — its own plan, following the M14/M15 shape
  (a two-sided swap, not a one-sided removal).
- Re-indentation, search/filter, undo/redo — unchanged deferrals from the M8-M17 plans' "Not in"
  sections.

## File structure

```
crates/tagy-core/src/
  edit.rs    New `widen_for_trailing_comment(siblings: &[Node], text: &str, index: usize,
             span_end: usize) -> (usize, usize)`, next to `widen_for_trailing_blank`/
             `is_trailing_comment`: when `siblings[index + 1]` exists and
             `is_trailing_comment(siblings, index + 1, text)` is true, returns that Comment's own
             `span.end` and `index + 2`; otherwise `(span_end, index + 1)` unchanged — the same
             shape `widen_for_trailing_blank` already uses, one sibling slot forward.

             No other `edit.rs` change: `blank_trim_shape`'s own guard already reads only
             `old_range`'s *last* Node (confirmed in its doc comment, M10) regardless of what
             `old_range` covers before it, and `splice`'s own default path (the one `delete_node`
             already falls through to today, deleting its widened `old_range` and reparsing)
             already carries ids across an `old_range` of any length — so an `old_range` that now
             also includes one swallowed Trailing comment needs no new shape.
  session.rs `delete_node`: inserts one new call between the existing leading-comments widen and
             the existing Trailing-blank-lines widen — `widen_for_trailing_comment(siblings,
             &self.text, index, span.end)` returns `(comment_end, after_comment_index)`; the
             existing `widen_for_trailing_blank` call changes its `index` argument from `index`
             to `after_comment_index - 1` (the swallowed comment's own index when there was one,
             `index` itself otherwise) and its `span_end` argument from `span.end` to
             `comment_end` — so a Trailing-blank-lines run right after a swallowed Trailing
             comment is captured too, matching Extent's own order (Node, Trailing comment,
             Trailing blank lines). `cut`: no change, inherits through `delete_node` same as
             M9/M10.
tests/intents.rs
  New tests (`// --- Extent: Trailing comment for Delete and Cut (M18) ---`):
  - a target with a direct Trailing comment (no separator) is deleted together with it
  - a target's Trailing comment plus a following Trailing-blank-lines run are both swallowed
  - a comment on its own next line after the target (not trailing — M17's own "not trailing"
    shape) is left standing, keeps its row
  - a comment *before* the target (its leading comment, not a Trailing comment of it) is
    unaffected by this change — already covered by M10, confirmed still green
  - `cut` removes the Trailing comment from the document but its returned text stays the target's
    own text only (the same asymmetry M9/M10 already confirmed for the other two Extent pieces)
```

**Acceptance:** every M1-M17 test still passes unchanged (additive case, tried only when
`siblings[index + 1]` is a Trailing comment of the target); `cargo test -p tagy-core`,
`cargo clippy -p tagy-core --all-targets -- -D warnings`, `cargo fmt -p tagy-core` (check clean),
`cargo check -p tagy-core --target wasm32-unknown-unknown` all green.

## Docs to update once this lands

`CHANGELOG.md`, `docs/plan/BACKLOG.md` (open and close this plan's row),
`docs/reference/ARCHITECTURE.md`, `docs/plan/README.md` — same closing mechanics as M1-M17's.

## Build-order rationale

The one new `edit.rs` helper first (pure addition, no caller yet), then the one changed method
(`delete_node`; `cut` needs no code change at all), then tests, then the same gate-and-paperwork
close every milestone has used.

## Open questions for the owner

- Confirm the M18 cut: **Trailing comment** only, for `DeleteNode`/`Cut`; `MoveTo`'s and `mv`'s
  own Extent-awareness for it stay their own later plans — see "Why this is only one slice"
  above.
- Confirm the swallowed order: Node, then its Trailing comment (if any), then a Trailing
  blank-line run (if any) right after *that* — matching the glossary's own Extent listing order,
  and meaning a blank-line run is looked for right after the comment, not between the Node and
  the comment (there is no such gap by `is_trailing_comment`'s own definition: a gap with a line
  break in it means no Trailing comment to begin with).
- Confirm `cut`'s returned text stays the target's own text only (no Trailing-comment text in the
  returned string), even though the *document*-side deletion now removes it too — the same
  asymmetry M9/M10 already confirmed for Trailing blank lines and leading comments.

## Landed

All three questions above approved as drafted and implemented without change. One addition
found during implementation: a pre-existing M9 test (`delete_node_followed_by_a_comment_with_
no_whitespace_is_unaffected`) exercised exactly this plan's new sweep and its expectation
flipped — renamed to `…_sweeps_it_too`, documenting the behavior change rather than reverting it,
the same way M17 handled its own three affected `MoveTo` tests.
