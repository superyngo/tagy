# tagy-core M23: a Trailing comment after a space

Status: Done

**Goal:** in `<a/> <!--c-->`, the comment belongs to `a`, as it already does in `<a/><!--c-->`. The
**Detail panel** of `a` shows it, and deleting, cutting or moving `a` takes it along (BACKLOG O46).
This replaces what M17 accepted.

**Source of truth:** `docs/reference/glossary.md`, **Trailing comment** ("a comment on the same line
after a **Node**") and **Extent**; `docs/spec/2026-11-27-document-tree.md`, stories 29 and 54.

**Terminology:** no new glossary entry.

## What was found

Checked 2026-12-23 by running the core at `9ed3453`.

| Document | Today | Cause |
|---|---|---|
| `<a/> <!--c-->` | The space has a **View row** and owns `c`. Deleting `a` leaves `c` | `edit::is_trailing_comment` takes the nearest sibling that is not hidden whitespace, and a single space is not hidden |
| `<a/><!--c--><!--d-->` | `d` shows nowhere: no row, not in any **Detail panel** a user can reach | `d` counts as the **Trailing comment** of `c`, which has no row itself |
| `txt`, then `<!--c-->` on the next line | `c` has no row and belongs to the text | The line break is inside the text **Node**, where the check does not look |

## Behavior

1. A **Comment** is a **Trailing comment** when a **Node** other than a **Comment** ends on the same
   line before it, with nothing or only spaces and tabs between.
2. Those spaces have no **View row**. They go with the comment on delete, cut and move.
3. A **Node** has at most one **Trailing comment**. A further comment on the line gets a row of its
   own, goes with neither the **Node** before it nor the one on the next line.
4. A comment after the parent's open tag, as in `<r> <!--c-->`, follows no **Node**, so it gets a row.
5. Text can still own a comment on its last line, as in `one <!--c--> two`.

```text
before                     delete a, today         delete a, M23
<r>                        <r>                     <r>
  <a/> <!--c-->               <!--c-->               <b/>
  <b/>                       <b/>                  </r>
</r>                       </r>
```

## Approach

One rule in one place, `crates/tagy-core/src/edit.rs`:

- `same_line_neighbor`: the sibling before a **Node** on the same line, past a blank. It reads the
  source text, since a line break outside the root is not a **Node**.
- `is_trailing_comment` uses it; the new `trailing_comment_of` is the same question from the other
  side. `widen_for_trailing_comment`, `widen_for_preceding_comment`, `Session::trailing_comment` and
  `placed_insert` call these instead of looking at `index + 1` themselves.
- `widen_for_leading_comments` stops at a comment that shares its line (question 1).
- `tree/view.rs` `has_row` hides the blank before a **Trailing comment**.

`tagy-tui` needs no change: it already shows `Detail::trailing_comment`.

A trial of this outside the repo touched those files only. One existing test changes, the one that
records M17's behavior (`comment_after_a_same_line_visible_separator_is_still_trailing`); with the
recommended answer to question 1, four `MoveTo` tests as well. The random edit sequence passed, and
so did every sibling list of up to five pieces under move, delete and insert, followed by undo.

## Tasks

- [x] **1. Tests first.** The three rows of the table, delete, cut, `Move`, `MoveTo` and insert
      around `<a/> <!--c-->`, and a comment after an open tag. They fail.
- [x] **2. The rule** in `edit.rs`, `session.rs` and `tree/view.rs`. They pass, and so does the
      random sequence.
- [x] **3. Close.** `ARCHITECTURE.md`, `CHANGELOG.md`, BACKLOG O46, this plan; clippy, format, wasm;
      open a file with such a comment in `tagy` and read it in the **Detail panel**. One commit.

## Not in M23

- Editing a **Trailing comment** in a host. It has no row, and `Detail::trailing_comment` gives its
  text without an ID, so `EditComment` cannot be aimed at it. Belongs to O40.
- The spaces left behind when the second comment on a line is deleted.

## Owner decisions (2026-12-23)

The owner accepted both recommendations.

1. In `<r> <!--c-->` with `<b/>` on the next line, does `c` go when `b` is deleted?
   **Recommended: no.** A comment after an open tag usually describes the parent, so a leading
   comment must start its own line. That is what happens today with the space; without it, as in
   `<r><!--c-->`, `c` goes along today and would stop doing so. Four `MoveTo` tests change.
   Otherwise `c` goes along in both forms, and today's result with the space is lost.
2. With two comments after a **Node**, does the second get a row (rule 3)?
   **Recommended: yes.** Nothing is hidden, and the **Detail panel** keeps one comment. The other way
   is that all of them belong to the **Node**: closer to the glossary's words, but the **Detail
   panel** and the public `trailing_comment` then need a list.

## Result

2026-12-23. All tests of both crates pass, with clippy, format and wasm clean. Every sibling list of
up to five pieces was moved, deleted and inserted around, then undone: no panic, and no delete or
insert refused. Opened in `tagy`: `<a/> <!--about a-->` shows the comment in the **Detail panel** of
`a` and no row for the space; the second comment on a line has its row.

Beyond the plan: `widen_for_following_comments` uses the same "starts its own line" rule, so `Move`
steps over a second comment on a line alone, not over the **Node** on the next line with it.
