# tagy-core M15: Extent — leading comments for Move (Up/Down)

Status: Draft

**Goal:** give `mv` (`Move`'s `Up`/`Down` same-parent swap, M7; M14 gave it Trailing-blank-lines
awareness) its own Extent-awareness for **leading comments** too — completing the Extent series
`mv` started in M14, the same pairing M9/M10 shipped for `DeleteNode`/`Cut` and M12/M13 shipped
for `MoveTo`. Flagged and deferred by both M14 ("Not in M14") and M11 as its own, genuinely
two-sided design question. Confirmed via direct Session-seam probes (reverted) that this is
**two separate bugs today**, not one:

1. **Up** — a target can swap with its own leading comment directly, instead of traveling with
   it: `<root><p/>\n<!--c--><t/></root>`, `Move(t, Up)` produces
   `<root><p/>\n<t/><!--c--></root>` — `t` ends up *after* its own comment, stranding it behind
   instead of leading `t` at its new position.
2. **Down** — a target can land on a comment that is actually a *different* Node's leading
   comment (attached forward to whatever follows it), detaching it from its real owner:
   `<root><t/>\n<!--c--><e/></root>`, `Move(t, Down)` produces `<root><!--c-->\n<t/><e/></root>`
   — `c` (`e`'s own leading comment) ends up stranded between `c` and `e`, no longer attached to
   `e` at all.

**Trailing comment**, re-indentation, and the rest stay deferred (see "Not in M15").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md`, story 53 (`Move` up/down swaps with
the nearest visible sibling), story 54 ("a moved Node keeps its leading comments and Trailing
comment"), §Comments and Remark ("directly above... no blank line between"), §Node identity ("an
Intent never changes the ID of a Node it did not create or delete"). `docs/reference/glossary.md`'s
**Extent**, leading comments (named inside **Extent**), and **Move** entries already cover this.
Follows on from `docs/plan/2026-12-09-tagy-core-m10-plan.md` (M10, the backward comment-sweep this
plan reuses via `widen_for_leading_comments`) and `docs/plan/2026-12-09-tagy-core-m14-plan.md`
(M14, done; the "only one side is cheap, the other needs a new shape" pattern this plan repeats
in mirror) — read both first; this plan only lists what changes.

**Terminology:** no new glossary entry expected — confirm in "Open questions".

## Why this isn't M14's finding repeated

M14 found "only `hi` needs widening" because Trailing-blank Extent runs *forward*, the same
direction `move_shape` already keeps fixed between the swapped pair. Leading-comment Extent runs
*backward* — the opposite direction — so `mv` has two distinct problems here, not one:

- (a) **Partner selection itself is wrong.** Today's "nearest visible sibling" search
  (`partner_index`) can land directly *on* a comment that belongs to someone else — both bugs
  above are this, in each direction.
- (b) **Once partner selection is fixed, both `lo` and `hi` must each bring their own complete
  leading-comment chain along** — symmetric to how `DeleteNode`/`MoveTo` already carry a moved
  Node's own leading comments (M10/M13), applied here to *both* sides of a swap, not just one.

## The fix

**1. Partner search** — reuse the existing `widen_for_leading_comments` (unchanged) to find
`target`'s own backward Extent boundary *before* searching, so the search never lands inside
`target`'s own chain:

- **Up:** search `(0..target_leading_start).rev()`, not `(0..index).rev()` — `target_leading_start
  = widen_for_leading_comments(siblings, &self.text, index)`.
- **Down:** the existing forward search can still land on a comment, but that comment may be
  attached *forward* to whatever follows it (bug 2) — needs a new, small forward-walking helper
  (mirroring `widen_for_leading_comments` in the opposite direction) that, given a found comment,
  walks forward through any (comment, blank-free-separator) pairs to its real attached owner, and
  returns that owner's index as the partner instead of the lone comment.

**2. Each swap endpoint brings its own chain.** Once `lo`/`hi` are settled by the fixed search:

- `lo`'s own chain sits *before* `lo`, already outside the touched range — needs the splice's own
  **start** widened backward, the same mechanical shape M9/M13 already use (reused, not new).
- `hi`'s own chain sits *inside* the already-touched "middle" zone (its own tail, right against
  `hi`'s own core) — the genuinely new wrinkle, since `move_shape`/`move_trailing_blank_shape`
  currently preserve "middle" as one untouched blob. `hi`'s own chain must be peeled off that
  blob's tail and relocated to travel with `hi` to its new position. A new `edit.rs` shape,
  carrying each comment (and its own separator) its own old id — never fresh, per §Node identity,
  same as M10/M13.

## Interaction with M14 (Trailing blank lines)

Independent in the ordinary case: M14 only ever touches `hi`'s *forward* side (after its core);
M15 only ever touches `lo`'s and `hi`'s *backward* side (before their own cores). They compose
without conflict for ordinary documents.

One residual, rare combination is an open question for the owner: if `hi` has *both* its own
trailing-blank run *and* its own leading-comment chain, *and* the "true middle" left between `lo`
and `hi`'s chain is empty, *and* `lo` itself happens to be a plain visible Text sibling, the
captured trailing-blank run could in principle need to merge directly into `lo`'s own core text —
a shape no existing or planned shape function recognizes. Proposed handling: the shape match
simply fails to recognize this and the existing content-mismatch check (`carry_ids`) turns it into
a Refusal — a safe failure (never a silent miscarry), not a handled case, for this plan.

## Not in M15

- The rare M14×M15 combination above — stays a Refusal, not a feature; its own later plan if it's
  ever hit in practice.
- **Trailing comment**, re-indentation, search/filter, undo/redo — unchanged deferrals from the
  M9-M14 plans' "Not in" sections.

## File structure

```
crates/tagy-core/src/
  edit.rs      - new forward-comment-chain-owner helper (mirrors widen_for_leading_comments);
                 new shape function peeling hi's own leading-comment chain off "middle"'s tail
  session.rs   - mv: partner search widened past target's own chain (Up) / past a found
                 comment's own chain to its real owner (Down); splice start widened backward for
                 lo's own chain; new shape call added to the replacement-text assembly
tests/
  intents.rs   - Move Extent: leading comments (M15) — at least: Up no longer swaps with its own
                 comment; Down no longer detaches another Node's comment; both lo and hi's own
                 comments travel with them; a comment with no attachment (orphaned, blank line on
                 both sides) still swaps normally as its own visible sibling; regression — mv with
                 no leading comments anywhere behaves exactly as M7+M14.
```

## Build-order rationale

Same "new mechanism first" order M4-M14 used: the forward-walking helper and the new peel-off
shape in `edit.rs` before `mv`'s own call sites that depend on them. Then `mv`'s own partner-search
and replacement-assembly changes. Then the same gate-and-paperwork closing tasks M1-M14 used.

## Open questions for the owner

- Confirm the diagnosis: two separate bugs (own-comment-as-partner on Up; detaching another
  Node's leading comment on Down), not one — both confirmed via direct probes against the real
  Session seam, reverted.
- Confirm the fix shape: `lo`'s own chain (backward, outside the touched range) reuses the
  existing cheap mechanism M9/M13 already have; `hi`'s own chain (backward, inside the old
  "middle") needs a genuinely new shape, peeling it off "middle"'s tail; a new, small
  forward-walking helper resolves Down's partner search to the comment's real owner.
- Confirm the rare M14×M15 combination (hi's trailing blank + hi's leading comments + empty true
  middle + lo being plain visible Text) is acceptable as a Refusal rather than a handled case for
  this plan.
- Confirm no new glossary entries are needed (**Extent**, leading comments, **Move** all already
  cover this).
