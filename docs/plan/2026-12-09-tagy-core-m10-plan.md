# tagy-core M10: Extent — leading comments for Delete and Cut (XML)

Status: Draft

**Goal:** make `DeleteNode` (and `Cut`, which already calls it) carry a target's **leading
comments** along with it — the second piece of **Extent**, and the other cheap one: a Comment
is already an ordinary Comment Node at its source position (M1), so finding "is the Node right
above the target a Comment, with no blank line between" reuses M9's own attachment check almost
as-is. **Trailing comment** and `Move`'s own Extent-awareness stay future work (see "Not in
M10").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Comments and
Remark ("a Comment directly above a Node with no blank line between is that Node's leading
comment... delete, move, and cut act on its Extent"), story 54 ("a moved Node to keep its
leading comments and Trailing comment"). `docs/reference/glossary.md`'s **Extent** entry already
names "leading comments (directly above, no blank line between)"; no entry of their own.
Follows on from `docs/plan/2026-12-09-tagy-core-m9-plan.md` (M9, done) — read it first; this
plan only lists what changes.

**Terminology:** no new glossary entry — **Extent**, **Comment**, and the "no blank line
between" attachment rule are already defined (confirm in "Open questions").

## Why this is only one slice of Extent

**Extent** is "the Node, its leading comments, its Trailing comment, and its Trailing blank
lines" (glossary). M9's own "Why this is only one slice" split the two remaining pieces apart
because they need unrelated detection work:

- **Leading comments** sit on ordinary Comment Node siblings, already in the tree at their
  source position (confirmed: `tree/project.rs` projects every `<!-- -->` as a Comment Node
  today, with no same-line/leading distinction yet). The only new test is "is the sibling right
  before this one a Comment, and is the separator between them free of a blank line" — the
  second half is exactly `trailing_blank_run_len(...) == 0`, the same helper M9 added, just read
  the other way (a separator's own blank-line run is 0 whether read as "nothing trails the Node
  above it" or "nothing leads into the Node below it").
- **Trailing comment**, per the glossary, is explicitly **not a Node**: "shown in the Detail
  panel", not a row. Every comment the parser sees today becomes a Comment Node regardless of
  whether it sits on its own line or trails another Node on the same line (confirmed in
  `tree/project.rs`) — giving `Trailing comment` its spec'd shape needs a parser/projection
  change (stop creating a Node for a same-line-after comment, carry its text on the preceding
  Node instead), not just a `splice` shape. That is real new design work, left for its own plan.

Shipping leading comments alone keeps this plan to the no-new-concept slice, the same
single-new-mechanism-per-plan shape M4-M9 each used.

## Not in M10

Left to later plans, each a BACKLOG row of its own once this one is done:

- **Trailing comment** as part of Extent — see "Why this is only one slice" above; needs a
  parser/projection change, not just a `splice` shape.
- **`Move`'s own Extent-awareness** — unchanged from M9's "Not in M9": a swap's two endpoints
  keep everything strictly between them untouched by design (M7); giving each endpoint its own
  Extent back is a different, two-sided redistribution problem from Delete's one-sided "swallow
  what surrounds it" — its own plan.
- Re-indentation, search/filter, undo/redo — unchanged deferrals from the M8/M9 plans' "Not in"
  sections.

## File structure

```
crates/tagy-core/src/
  edit.rs       New helper `is_comment(node: &Node) -> bool` (`pub(crate)`, beside
                `is_hidden_whitespace`): `node.kind` is `NodeKind::Leaf(LeafKind::Comment { .. })`.

                `blank_trim_shape`'s one range-length guard relaxes from `old_range.len() != 2`
                to `old_range.len() < 2`: the function never looks at what `old_range` covers
                *before* its last Node (the hidden-whitespace sibling swallowed by M9) — only
                that last Node and what sits immediately outside `old_range` on both sides decide
                the result, exactly like `merge_boundary_text`. So a wider `old_range` that also
                swallows one or more leading-comment-plus-separator pairs ahead of the deleted
                target (M10) already produces the right answer with no other change. Doc comment
                updated to say so; `splice`'s own doc comment's `blank_trim_shape` bullet and
                `merge_boundary_text`'s bullet get a one-line update noting `old_range` can now
                cover a leading-comment run too (no behavior change for either function beyond
                the guard).
  session.rs    `delete_node`: before computing `splice_end`/the old M9 `old_range`, scans
                backward from the target's own index through `siblings`: while the Node two
                positions back is a Comment (`edit::is_comment`) and the Node right before the
                current position is hidden whitespace (`edit::is_hidden_whitespace`) whose own
                `trailing_blank_run_len` is 0 (no blank line between this Comment and whatever
                follows it — the chain may stack more than one Comment this way), step back by
                two and keep scanning; otherwise stop. The resulting earliest index becomes the
                new `old_range` start and the splice's start byte offset (that first swallowed
                Comment's own `span.start`, or the target's own `span.start` when nothing
                matched) — M9's own `old_range` end / trailing-blank-lines logic is unchanged,
                just starting from this new, possibly earlier, index instead of always `index`.
                `cut`: no change — inherits this through `delete_node`, same as M9.
tests/intents.rs
  New tests (`// --- Extent: leading comments (M10) ---`):
  - a target with one leading Comment directly above it is deleted together with that Comment
  - a stack of two leading Comments, each with no blank line to the next, are all deleted together
  - a leading Comment separated from the target by a blank line is left alone (the M9-style
    attachment check fails)
  - a Comment that comes *after* the target (not before) is left alone — it is not a leading
    comment of anything this delete touches
  - both a leading comment and a Trailing-blank-lines run on the same delete, together
  - `cut` removes the leading comment from the document but its returned text stays the target's
    own text only (same asymmetry M9 confirmed for Trailing blank lines)
```

**Acceptance:** every M2-M9 test still passes unchanged (additive case, tried only when a Comment
sits directly above with no blank line); `cargo test -p tagy-core`,
`cargo clippy -p tagy-core --all-targets -- -D warnings`, `cargo fmt -p tagy-core` (check clean),
`cargo check -p tagy-core --target wasm32-unknown-unknown` all green.

## Docs to update once this lands

`CHANGELOG.md`, `docs/plan/BACKLOG.md` (open and close this plan's row),
`docs/reference/ARCHITECTURE.md`, `docs/plan/README.md` — same closing mechanics as M1-M9's.

## Build-order rationale

The `edit.rs` guard relaxation and `is_comment` helper come first (the one new, tiny mechanism),
then the one changed method (`cut` needs no code change at all), then tests, then the same
gate-and-paperwork close every milestone has used.

## Open questions for the owner

- Confirm the M10 cut: **leading comments** only, for `DeleteNode`/`Cut`; **Trailing comment**
  and `Move`'s own Extent-awareness stay deferred — see "Why this is only one slice of Extent"
  above.
- Confirm the attachment rule: a Comment is a leading comment of the Node directly below it when
  nothing but an ordinary one-line separator sits between them (reusing M9's
  `trailing_blank_run_len(...) == 0` check); a stack of such Comments, each attached to the next
  with no blank line anywhere in the chain, all travel together; a blank line anywhere in the
  chain stops it there.
- Confirm `cut`'s returned text stays the target's own text only (no leading-comment text in the
  returned string), even though the *document*-side deletion now removes the leading comment(s)
  too — the same asymmetry M9 already confirmed for Trailing blank lines.
- Confirm no new glossary entry is needed — **Extent** already names "leading comments" in its
  own entry; this plan is the first code to act on that half of it.
