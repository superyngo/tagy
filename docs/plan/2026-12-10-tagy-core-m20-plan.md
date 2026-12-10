# tagy-core M20: Extent — Trailing comment for Move (Up/Down)

Status: Draft

**Goal:** give `mv` (`Move`'s `Up`/`Down` same-parent swap, M7; M14 gave it Trailing-blank-lines
awareness, M15 leading comments) its own Extent-awareness for **Trailing comment** too —
completing the Extent series `mv` started in M14, the same three-piece coverage `DeleteNode`/`Cut`
reached in M9/M10/M18 and `MoveTo` reached in M12/M13/M19. Confirmed via direct Session-seam
probes (reverted) that this is, again, **two separate bugs today**, not one — the exact mirror of
M15's own leading-comment finding, trailing side instead of leading:

1. **Down** — a target can swap with its own Trailing comment directly, instead of traveling with
   it: `<root><a/><!-- c --><b/></root>`, `Move(a, Down)` produces
   `<root><!-- c --><a/><b/></root>` — `a` swaps with its own Trailing comment `c` (the nearest
   "visible sibling" forward, since a bare Comment isn't `is_hidden_whitespace`), and `a` never
   actually passes `b` at all: `b` is untouched, still last.
2. **Up** — a target can land on a comment that is actually a *different* Node's Trailing
   comment, detaching it from its real owner: same text, `Move(b, Up)` produces
   `<root><a/><b/><!-- c --></root>` — `c` (`a`'s own Trailing comment) ends up stranded after
   `b`, no longer attached to `a` (its real owner) at all; worse, `is_trailing_comment` would now
   read `c` as `b`'s own Trailing comment instead, a silent ownership change nothing asked for.

**Leading comments**, re-indentation, and the rest stay deferred (see "Not in M20").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md`, story 53 (`Move` up/down swaps with
the nearest visible sibling), story 54 ("a moved Node keeps its leading comments and Trailing
comment"), §Comments and Remark ("directly above... no blank line between" for leading;
**Trailing comment**'s own zero-gap rule, M17), §Node identity. `docs/reference/glossary.md`'s
**Extent**, **Trailing comment**, and **Move** entries already cover this. Follows on from
`docs/plan/2026-12-09-tagy-core-m14-plan.md` (Trailing blank lines for `mv`, the `hi`-only
widening this plan's `hi` side extends), `-m15-plan.md` (leading comments for `mv`, the
two-separate-bugs framing and the `move_leading_comments_shape` structure this plan mirrors), and
`docs/plan/2026-12-10-tagy-core-m18-plan.md`/`-m19-plan.md` (the `widen_for_trailing_comment`
helper and "always carried, no collision possible" reasoning this plan reuses) — read all before
this one; this plan only lists what changes.

**Terminology:** no new glossary entry expected — confirm in "Open questions".

## Why this mirrors M15, not repeats it

M15 found two bugs because leading-comment Extent runs *backward* from a Node, the opposite
direction `mv`'s own partner search (which only ever skips `is_hidden_whitespace`, never a bare
Comment) already walks in each direction. Trailing-comment Extent runs *forward* — so the same
two-bug shape recurs with the directions swapped:

- **Down**'s forward search can land directly *on* the target's own Trailing comment (bug 1,
  mirrors M15's **Up** bug: landing on the target's own chain).
- **Up**'s backward search can land on a comment that is actually attached *backward* to whatever
  precedes it — a different Node's own Trailing comment (bug 2, mirrors M15's **Down** bug:
  detaching a different Node's own chain from its real owner).

Once the search itself is fixed, the same `lo`/`hi` carry obligation M15 added for leading
comments applies here too, forward instead of backward: whichever endpoint ends up with its own
Trailing comment must bring it along to its new position, not leave it stranded with whoever now
occupies the old spot.

## The fix

**1. Partner search**, mirroring M15's own two fixes, trailing side:

- **Down:** widen the search's own start past `target`'s own Trailing comment first, reusing the
  existing `widen_for_trailing_comment` (unchanged) — `after_comment_index` becomes the search's
  start instead of `index + 1`, so the search never lands on `target`'s own comment.
- **Up:** the existing backward search can still land on a comment, but that comment may be
  attached *backward* to whoever precedes it (bug 2) — needs a new, small backward-walking helper
  (mirroring `widen_for_following_comments`, M15, in the opposite direction) that, given a found
  comment, resolves it to its real owner via `is_trailing_comment` (walking back through any
  chain of zero-gap comments, same as `is_trailing_comment`'s own backward walk) and returns that
  owner's index as the partner instead of the lone comment.

**2. Each swap endpoint brings its own Trailing comment.** Once `lo`/`hi` are settled by the fixed
search:

- `hi`'s own Trailing comment sits on `hi`'s *outer* (forward) side, past the already-widened
  range `widen_for_trailing_blank` (M14) covers — cheap, the same chaining shift M18/M19 already
  established: `widen_for_trailing_comment` runs first, `widen_for_trailing_blank` re-runs
  starting from the swallowed comment's own index, exactly mirroring `delete_node`'s own M18
  composition. `hi_old_range_end`/`hi_widened_end` grow by the same mechanism, not a new one.
- `lo`'s own Trailing comment sits on `lo`'s *inner* (forward) side — the genuinely new wrinkle,
  the forward mirror of M15's own hardest piece (`hi`'s own leading chain peeled off `old_middle`'s
  tail). It must be peeled off `old_middle`'s own *head* (right after `lo`'s core) and relocated
  to travel with `lo` to its new (later) position. A new `edit.rs` shape function,
  `move_trailing_comments_shape` (forward mirror of M15's `move_leading_comments_shape`), carrying
  the comment (and its own zero-width attachment) its own old id — never fresh, per §Node identity
  — the same as M10/M13/M18/M19 already do for comments elsewhere.

## Interaction with M14/M15 (and M18/M19's reused pieces)

Independent in the ordinary case, mirroring M15's own note on M14: `hi`'s side composes for free
(the same outer-boundary widening mechanism M14/M18/M19 all already share); `lo`'s side is new.

One residual, rare combination is an open question for the owner, the trailing-side mirror of
M15's own open question: if a single swap endpoint has *both* its own leading-comment chain
(M15) *and* its own Trailing comment (M20) at the same time — e.g. `lo` has a leading chain above
it *and* a Trailing comment right after it, or `hi` has both — composing all four possible groups
(`lo`-leading, `lo`-trailing, `hi`-leading, `hi`-trailing) in one shape match is a combinatorial
widening of `move_leading_comments_shape`/`move_trailing_comments_shape` neither of which was
designed to recognize the other's groups. Proposed handling, same convention M15 already used for
its own rare M14×M15 case: when both a node's own leading chain and its own Trailing comment are
present on the *same* swap, the shape match simply fails to recognize the combined content and
`carry_ids`'s existing content-mismatch check turns it into a Refusal — a safe failure, not a
handled case, for this plan.

## Not in M20

- The rare combined-chain case above — stays a Refusal, not a feature; its own later plan if it's
  ever hit in practice.
- Re-indentation, search/filter, undo/redo — unchanged deferrals from the M7-M19 plans' "Not in"
  sections.

With this plan, `DeleteNode`/`Cut` (M9/M10/M18), `MoveTo` (M11/M12/M13/M19), and `Move`'s own `mv`
(M7/M14/M15/M20) all reach full three-piece Extent-awareness — the whole Extent series this
plan's goal line named across M9-M19 is complete.

## File structure

```
crates/tagy-core/src/
  edit.rs    New: a small backward-walking helper (name TBD at build time, e.g.
             `widen_for_preceding_comment`), mirroring `widen_for_following_comments` (M15) in
             the opposite direction, used by `mv`'s own Up-direction partner search. New:
             `move_trailing_comments_shape`, forward mirror of `move_leading_comments_shape`
             (M15) — peels `lo`'s own Trailing comment off `old_middle`'s head, carrying its own
             id. Reused unchanged: `widen_for_trailing_comment` (M18), `is_trailing_comment`
             (M17).
  session.rs `mv`: Down's partner search starts from `widen_for_trailing_comment`'s own
             `after_comment_index` instead of `index + 1`; Up's partner search resolves a found
             comment through the new backward-walking helper before accepting it as `partner_index`.
             `hi`'s own existing `widen_for_trailing_blank` call gains the same chained
             `widen_for_trailing_comment` call M18/M19 already use ahead of it. Text assembly
             gains `lo`'s own Trailing-comment text, composed the same way `hi_own_comments_text`
             already is today (mirrored to the forward side).
tests/intents.rs
  New tests (`// --- Move Extent: Trailing comment (M20) ---`): Down no longer swaps with its own
  Trailing comment; Up no longer detaches another Node's Trailing comment from its real owner;
  both `lo` and `hi`'s own Trailing comments travel with them after a swap; a Comment with no
  attachment either way (a genuine standalone visible sibling — blank line on both sides) still
  swaps normally as its own Node; regression — `mv` with no Trailing comments anywhere behaves
  exactly as M7+M14+M15.
```

## Build-order rationale

Same "new mechanism first" order M4-M19 used: the backward-walking helper and the new peel-off
shape in `edit.rs` before `mv`'s own call sites that depend on them. Then `mv`'s own partner-search
and replacement-assembly changes. Then the same gate-and-paperwork closing tasks M1-M19 used.

## Open questions for the owner

- Confirm the diagnosis: two separate bugs (own-comment-as-partner on Down; detaching another
  Node's Trailing comment on Up), the trailing-side mirror of M15's leading-comment bugs — both
  confirmed via direct probes against the real Session seam, reverted.
- Confirm the fix shape: `hi`'s own Trailing comment (forward, outside the touched range already)
  reuses the existing cheap M18/M19 chaining mechanism; `lo`'s own Trailing comment (forward,
  inside the old "middle") needs a genuinely new shape, peeling it off `old_middle`'s head; a new,
  small backward-walking helper resolves Up's partner search to the comment's real owner.
- Confirm the rare combined-chain case (a single swap endpoint with both its own leading chain
  *and* its own Trailing comment at once) is acceptable as a Refusal rather than a handled case
  for this plan — the same convention M15 already used for its own rare M14×M15 combination.
- Confirm no new glossary entries are needed (**Extent**, **Trailing comment**, and **Move** all
  already cover this).
