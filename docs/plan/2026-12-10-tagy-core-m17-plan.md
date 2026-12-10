# tagy-core M17: Trailing comment — detection, row-hiding, query surface

Status: Done

**Goal:** give **Trailing comment** (spec story 29, §Comments and Remark) its first real
existence in tagy-core: detect that a Comment sits on the same source line right after a Node,
stop it from getting its own View row, and expose its text through a minimal Session query so a
host's Detail panel can show it. **Extent**-awareness — carrying a Trailing comment along with
`DeleteNode`/`Cut`, `MoveTo`, and `Move`'s own `mv` — is deliberately left to later plans, the
same way M7 (detection) and M16 (row-hiding) split hidden-whitespace's own two pieces.

**Source of truth:** `docs/reference/glossary.md`'s **Trailing comment** entry ("A comment on the
same line after a Node. Not a Node and not a View row: shown in the Detail panel; part of its
Node's Extent"); `docs/spec/2026-11-27-document-tree.md` §Comments and Remark ("A comment on the
same line after a Node is a Trailing comment: not a Node or row, shown in the Detail panel. Both
[leading comments and Trailing comment] belong to the Node's Extent") and story 29.

**Terminology:** no new glossary entry — **Trailing comment** and **View row** already state the
rule this plan implements.

## Scope: detection + row-hiding + query surface, not Extent-carry

Three pieces, same shape as M7/M16 (W7's own split):

1. **Detection** (`edit.rs`): a Comment is `prev`'s Trailing comment when `prev` is its nearest
   preceding sibling that is *not* hidden whitespace (W7), and the whole source span from `prev`'s
   end to the Comment's start contains no line break — covering both "no separator at all" and "a
   same-line hidden-whitespace separator" (a hidden-whitespace Node, by definition, contains a
   line break itself, so walking back through one and finding none in between still correctly
   excludes it when the whitespace itself carries the break).
2. **Row-hiding** (`view.rs`): a Node detected as a Trailing comment produces no row, the same as
   a hidden-whitespace Node (M16) — it is always a Leaf (`LeafKind::Comment`), so nothing is lost
   from the recursion either.
3. **Query surface** (`session.rs`): a plain Session method, `trailing_comment(id) -> Option<
   String>`, returning the Comment's own text when `id`'s Node has one right after it — the same
   "plain method, not an Intent" shape M8 used for `copy`/`cut` (`dispatch`'s `Result<(),
   Refusal>` has nowhere to carry returned text). No `Snapshot`/`ViewRow` field: M1 deferred the
   whole Detail panel surface ("Not in M1"), and a single on-demand query needs no new struct.

## Not in M17

Left to later plans, each its own BACKLOG row once this one is done:

- **Extent**-awareness for `DeleteNode`/`Cut` (carry a Trailing comment along with its Node,
  mirroring M9's Trailing-blank-lines and M10's leading-comments slices).
- **Extent**-awareness for `MoveTo` (mirroring M12/M13).
- **Extent**-awareness for `Move`'s own `mv` (Up/Down) (mirroring M14/M15).
- Any change to `is_hidden_whitespace`, `is_comment`, or any `splice` shape — this plan only adds
  a new detection helper and two callers (`view.rs`, `session.rs`); M7-M16's own behavior is
  unchanged.
- A full Detail panel model (fields, other Node kinds' whole-text queries) — out of scope since
  M1; this plan's `trailing_comment` method is the minimum one query a host needs today.

## File structure

```
crates/tagy-core/src/
  edit.rs     New `pub(crate) fn is_trailing_comment(siblings: &[Node], index: usize, text:
              &str) -> bool`: `siblings[index]` must be `is_comment`; walk backward from
              `index` skipping any `is_hidden_whitespace` siblings to the nearest real one;
              `false` if none exists (first in the list, or only whitespace precedes it);
              otherwise `true` iff `text[real_prev.span.end..siblings[index].span.start]`
              contains no `\n`/`\r`.
  tree/view.rs  `rows`/`push` thread a `text: &str` parameter through (needed for the span
              lookup above); both the top-level loop and `push`'s own per-Element children
              loop become sibling-and-index-aware (`enumerate`) so `is_trailing_comment` can
              see each Node's immediate predecessor; a Node it flags produces no row,
              `push` returning before recursing (same shape as M16's hidden-whitespace check).
  session.rs  New `pub fn trailing_comment(&self, id: NodeId) -> Option<String>`: `locate`
              (M2) the id's path, split into parent path + its own index, `children_at` (M6)
              for the sibling slice, then check `is_trailing_comment` against `index + 1` and
              return that Comment's own text content when it matches.
crates/tagy-core/tests/
  intents.rs  New tests: a Comment directly after a Node on the same line gets no row and
              `trailing_comment` returns its text; a Comment on its own next line (an ordinary
              leading-or-standalone comment) still gets a row and `trailing_comment` returns
              `None`; a Comment after a same-line visible separator (e.g. `<a/> <!--c-->`, a
              single space, no line break) is still a Trailing comment; a Comment as the very
              first Node in a sibling list is never a Trailing comment (nothing to trail).
```

## Task 1: detection helper

**Files:** `crates/tagy-core/src/edit.rs`

- [x] `is_trailing_comment(siblings, index, text)` as described above, next to `is_comment`/
      `is_hidden_whitespace`.
- [x] Coverage for direct adjacency, same-line-space adjacency, a line break in between (not
      trailing), and first-in-list (not trailing) — `edit.rs` has no unit-test module of its own
      (`is_hidden_whitespace`/`is_comment` have none either, confirmed before writing), so these
      landed as `tests/intents.rs` integration cases alongside Task 2/3's, matching the existing
      convention rather than inventing a new one.

**Acceptance:** `cargo test -p tagy-core` green; no caller yet, this task is pure addition.

## Task 2: row-hiding in `view.rs`

**Files:** `crates/tagy-core/src/tree/view.rs`

- [x] Thread `text: &str` through `rows`/`push`; make both sibling loops index-aware; skip a row
      (and the `push` call entirely) for a Node `is_trailing_comment` flags against its own
      sibling list.
- [x] `Session::snapshot` (session.rs) passes `&self.text`.
- [x] Update `view.rs`'s module/`rows` doc comments.

**Acceptance:** M1-M16's `view.rs` unit tests still pass unchanged (none depend on a Trailing
comment fixture); the four new `intents.rs` cases above for row-hiding specifically.

## Task 3: query surface

**Files:** `crates/tagy-core/src/session.rs`

- [x] `Session::trailing_comment(id) -> Option<String>` as described above.
- [x] Doc comment citing §Extent/story 29, next to `copy`/`cut`'s own doc comments.

**Acceptance:** the `intents.rs` cases above also assert `trailing_comment`'s return value
directly (`Some("...")` / `None`).

## Task 4: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md`, `docs/reference/ARCHITECTURE.md`,
`docs/plan/README.md`

- [x] `docs/reference/ARCHITECTURE.md`: note Trailing comment detection/row-hiding/query surface,
      and that Extent-awareness for the three mutating Intents stays deferred.
- [x] Close this plan's BACKLOG row; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [x] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1-M16's closing tasks.

## Build-order rationale

Detection first (Task 1, no caller, fully unit-testable alone) — exactly M7's own position
relative to M16, but this time both consumers (`view.rs`, `session.rs`) land in the same plan
since nothing else needs the detection yet. Row-hiding (Task 2) and the query surface (Task 3)
are independent callers of Task 1's helper and could ship in either order; Task 2 first because
it is the user-visible half story 29 asks for ("shown in the Detail panel" presumes it is *not*
cluttering the tree first).

## Open questions for the owner

- Confirm the M17 cut: detection + row-hiding + a minimal query method only; Extent-awareness for
  `DeleteNode`/`Cut`, `MoveTo`, and `mv` all deferred to M18+ (three further plans, mirroring how
  hidden-whitespace's own Extent-adjacent work was never needed — Trailing comment is a real Node
  that must travel with its owner, unlike whitespace).
- Confirm the "walk back past hidden whitespace to the nearest real sibling, then check the whole
  span for a line break" detection rule — this is the plan's own interpretation of "a comment on
  the same line after a Node", not quoted verbatim from the spec; it reuses the same backward-skip
  shape `Move`'s neighbor search and M10's leading-comment sweep already use, rather than
  inventing a new rule.
- Confirm `trailing_comment(id) -> Option<String>` is the right minimal surface (matching
  `copy`/`cut`'s plain-method pattern) rather than waiting for a full Detail panel model.
