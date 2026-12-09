# tagy-core M9: Extent — Trailing blank lines for Delete and Cut (XML)

Status: Done

**Goal:** make `DeleteNode` (and `Cut`, which already calls it) carry a target's **Trailing
blank lines** along with it, closing the one piece of **Extent** that is cheap and
unambiguous to take next: no new Node kind, no new adjacency rule, just a shape check beside
`merge_boundary_text`/`wrap_shape`/`move_shape` in `edit.rs`'s `splice`. Leading comments,
**Trailing comment**, and `Move`'s own Extent-awareness stay future work (see "Not in M9").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Comments and
Remark ("delete, move, and cut act on its Extent... copy, Remark, and Wrap act on the Node
alone"), §Trailing whitespace and Trailing blank lines ("the run of blank lines right after a
Node is part of its Extent... nothing new is stored"), story 74 ("a Node's Trailing blank
lines to go with it when I delete, move, or cut it, so the spacing between the remaining Nodes
stays as it was"). `docs/reference/glossary.md` already has **Extent** and **Trailing blank
lines** entries (added with the O1 spec, unused by code until now). Follows on from
`docs/plan/2026-12-08-tagy-core-m8-plan.md` (M8, done) — read it first; this plan only lists
what changes.

**Terminology:** no new glossary entry — **Extent** and **Trailing blank lines** are already
defined (confirm in "Open questions"); this plan is the first code to act on either.

## Why this is only one slice of Extent

**Extent** is "the Node, its leading comments, its Trailing comment, and its Trailing blank
lines" (glossary). The three pieces need unrelated detection work:

- **Trailing blank lines** already exist as whitespace-only Text Node siblings (W7) — finding
  them is "is the next sibling hidden whitespace, does its content contain a blank line", reusing
  `edit::is_hidden_whitespace` (M7) almost as-is. No new concept.
- **Leading comments** and **Trailing comment** need a same-line/blank-line *adjacency*
  classification between a Comment and its neighbor that nothing in the tree computes today
  (`§Comments and Remark`'s "directly above... no blank line between" / "on the same line
  after") — real new design work, and `Comment` rows aren't even hidden by any view toggle check
  at the core level yet.

Shipping Trailing blank lines alone keeps this plan to the one new mechanism, the same
single-new-mechanism-per-plan shape M4-M8 each used; comments are a BACKLOG row of their own
once this lands (confirm in "Open questions").

## Not in M9

Left to later plans, each a BACKLOG row of its own once this one is done:

- **Leading comments** and **Trailing comment** as part of Extent — see "Why this is only one
  slice" above; needs its own adjacency design.
- **`Move`'s own Extent-awareness** — the glossary's Extent definition already names `Move`
  alongside delete/cut, but `mv`'s swap keeps everything strictly *between* the two endpoints
  untouched by design (M7); giving a swap's two endpoints their *own* Trailing blank lines back
  means redistributing that shared middle text between them, a different (two-sided) problem
  from Delete's one-sided "swallow what follows, keep one separator" — its own plan.
- Re-indentation, search/filter, undo/redo — unchanged deferrals from the M8 plan's "Not in M8".

## File structure

```
crates/tagy-core/src/
  edit.rs       New helper `trailing_blank_run_len(ws_content: &str) -> usize`: byte length, from
                the start of a hidden-whitespace Node's own content, of the blank-line run to
                swallow — 0 when that content has fewer than two line breaks (no blank line
                exists, the ordinary one-line separator case M4-M8's tests already lock in).
                Otherwise the offset of the content's *last* `\n` (so the final line — the
                indentation leading into whatever comes next — always survives untouched).
                New shape check `blank_trim_shape` in `splice`, alongside `merge_boundary_text`/
                `wrap_shape`/`move_shape`: `old_range` covers exactly two Nodes (the deleted
                target and the hidden-whitespace sibling right after it); matches when `new`'s
                replacement at that position is exactly one hidden-whitespace Text Node whose
                content is that sibling's own content with its blank-line run removed — carries
                the *surviving whitespace sibling's own old id* forward (nothing new is stored,
                nothing new is created either).
  session.rs    `delete_node`: after locating the target, also looks at the very next sibling;
                when it is hidden whitespace (`edit::is_hidden_whitespace`) with a nonzero
                `trailing_blank_run_len`, extends the splice to cover target + that run (not the
                whole sibling) and widens `old_range` to the two-Node pair instead of the
                single target. Otherwise unchanged from M4. `cut` is untouched — it already calls
                `delete_node`, so it carries Trailing blank lines automatically once `delete_node`
                does.
crates/tagy-core/tests/
  intents.rs    Delete with a genuine blank-line run after the target (confirms the run is gone,
                one normal separator remains, the whitespace sibling keeps its own id); Delete
                with the *ordinary* M4 fixture (`delete_node_merges_boundary_whitespace_from_a_
                middle_sibling`, no blank line either side) stays green unchanged, confirming
                `trailing_blank_run_len` returns 0 and nothing new fires; `cut` with a blank-line
                run (same check, through `Cut`); a target with no following sibling at all, and
                one whose following sibling is not hidden whitespace (a Comment or an Element),
                behave exactly as M4-M8 already do.
```

## Task 1: `trailing_blank_run_len` and `blank_trim_shape`

**Files:** `crates/tagy-core/src/edit.rs`

- [x] `trailing_blank_run_len(ws_content: &str) -> usize`: count `ws_content`'s `\n` bytes; fewer
      than two means no blank line exists, return 0. Otherwise return the byte offset of the
      *last* `\n` — everything before it (the Node's own line ending, plus every fully blank line
      after it) is the run to swallow; everything from that last `\n` onward (the final
      newline-plus-indentation leading into the next real sibling, or the parent's close tag) is
      always kept.
- [x] `blank_trim_shape`: `old_range` is exactly two Nodes (target, then a hidden-whitespace
      Node). Matches when `new`'s replacement at that position is exactly one hidden-whitespace
      Node whose content equals the old whitespace Node's content with its own
      `trailing_blank_run_len` prefix removed — carries that surviving Node's *old* id forward
      (same convention `merge_boundary_text` uses for its merged Node). Falls back to `Ok(None)`
      (deferring to `splice`'s default path) when any of that doesn't line up, the same guard
      `wrap_shape`/`move_shape` already use.

      **Found during implementation:** when the target's *other* neighbor (`old_before`'s last
      Node, outside `old_range`) is also plain Text — the common case for pretty-printed XML,
      where a target sits between two ordinary one-line whitespace separators — the trimmed
      remainder is textually adjacent to it after the edit and the two merge into one Node on
      reparse, the same boundary effect `merge_boundary_text` already carries for a plain delete.
      `blank_trim_shape` was extended, mirroring `merge_boundary_text`'s own check, to absorb that
      neighbor and carry *its* id forward instead of refusing on the content mismatch.

**Acceptance:** every M2-M8 test still passes unchanged (additive case, tried only when the
plain-delete, Wrap/Unwrap, and Move shapes don't already match).

## Task 2: `delete_node` grows an Extent check

**Files:** `crates/tagy-core/src/session.rs`

- [x] After finding the target and its index, look at `siblings[index + 1]` (if it exists): when
      `edit::is_hidden_whitespace` is true for it and `trailing_blank_run_len` on its content is
      nonzero, splice `target.span.start .. (whitespace.span.start + run_len)` instead of just
      `target.span`, and widen `old_range` to `index..index + 2`. Otherwise splice exactly
      `target.span` with `old_range` `index..index + 1`, unchanged from M4.
- [x] `cut`: no change — it calls `self.copy(target)` then `self.delete_node(target)`, so it
      inherits this for free (confirmed: `copy`'s *returned text* stays Node-only, per the spec's
      "copy... act on the Node alone" — only the document-side deletion grows to cover the
      Trailing blank lines, same asymmetry the spec states).

**Acceptance:** deleting a target with a genuine blank-line run after it removes the target and
that run, leaving exactly one normal separator before the next sibling, which keeps its own id;
the existing `delete_node_merges_boundary_whitespace_from_a_middle_sibling` fixture (no blank
line either side) is untouched; `Cut` shows the same blank-run removal while still returning only
the target's own text; a target with no following sibling, or a non-whitespace one, behaves as
before.

## Task 3: tests

**Files:** `crates/tagy-core/tests/intents.rs`

- [x] Collect Task 2's acceptance tests into the existing file, same shape as M2-M8's.

**Acceptance:** `cargo test -p tagy-core` green; `cargo check -p tagy-core --target
wasm32-unknown-unknown` and `tests/no_fs_gate.rs` still pass unchanged.

## Task 4: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md` (open and close this plan's row),
`docs/reference/ARCHITECTURE.md`, `docs/plan/README.md`

- [x] `docs/reference/ARCHITECTURE.md`: note that `DeleteNode`/`Cut` now carry a target's
      Trailing blank lines (the first Extent piece implemented), and that leading
      comments/Trailing comment/`Move` stay Node-only.
- [x] Close this plan's BACKLOG row; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [x] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1-M8's closing tasks.

## Build-order rationale

Task 1 builds the one new mechanism (a helper plus a `splice` shape check) before the Intent
code that depends on it, the same order M4-M8 used for their own new mechanisms. Task 2 is the
one changed method (`cut` needs no code change at all). Task 3-4 are the same gate-and-paperwork
shape as M1-M8's closing tasks.

## Open questions for the owner

- Confirm the M9 cut: **Trailing blank lines** only, for `DeleteNode`/`Cut`; leading comments,
  **Trailing comment**, and `Move`'s own Extent-awareness all deferred — see "Why this is only
  one slice of Extent" above.
- Confirm the boundary rule: swallow every fully blank line right after the target, always
  keeping the final newline-plus-indentation that leads into whatever comes next (or the parent's
  close tag) untouched — i.e. deleting a target with *zero* blank lines after it (just the
  ordinary single-line separator) changes nothing new, matching M4's existing accepted
  double-separator-merge behavior.
- Confirm `cut`'s returned text stays the target's own text only (no blank lines in the returned
  string), even though the *document*-side deletion now removes the blank-line run too — the
  asymmetry the spec itself states ("copy... act on the Node alone").
- Confirm no new glossary entries are needed (both terms already exist, unused by code until now).
