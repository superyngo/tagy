# tagy-core M16: View rows hide whitespace-only line-break Text nodes (W7)

Status: Draft

**Goal:** wire up `view.rs`'s own row-hiding for a hidden-whitespace Text Node (W7), the one
piece `edit::is_hidden_whitespace`'s own doc comment has flagged as owed since M7: "`Move` skips
over these... ahead of `view.rs`'s own row-hiding, which isn't wired up yet (M1-M7)." Every View
row today is one row per Node, with no exception — `view.rs::rows()`/`push()` never calls
`is_hidden_whitespace` at all.

**Source of truth:** `docs/reference/glossary.md`'s **View row** entry ("A hidden whitespace
Text node has none"); `docs/spec/2026-11-27-document-tree.md` §Whitespace (W7, "The tree hides
only those containing a line break... same-line spaces... show as content... Always shown inside
`<pre>` and `xml:space="preserve"`, and always shown when it is a CDATA section").
`crates/tagy-core/src/edit.rs`'s `is_hidden_whitespace` (M7) already implements the content-only
half of this rule (non-CDATA, whitespace-only, contains a line break) for `Move`'s own
sibling-skip and every `splice` shape's boundary checks; this plan is the first to use it for
View rows themselves.

**Terminology:** no new glossary entry — **View row** already states the rule this plan
implements; this plan is the first code to act on it.

## Scope: the content-only rule, not the `<pre>`/`xml:space="preserve"` exception

W7's hidden-whitespace rule has two parts: (a) a whitespace-only Text Node with a line break in
it produces no row, full stop — this is exactly what `is_hidden_whitespace` already checks; (b) an
exception, "always shown inside `<pre>` and `xml:space=\"preserve\"`" — this needs ancestor
context (is some enclosing Element a `<pre>`, or does it or an ancestor carry
`xml:space="preserve"`) that nothing in the tree or `view.rs` computes today, and that XML strict
parsing has no other use for yet (`<pre>` is an HTML concept; tagy-core is XML-only through M16).

This plan ships (a) only, reusing `is_hidden_whitespace` as-is — the same
single-new-mechanism-per-plan shape M9/M10 used for their own one-concept slices of **Extent**.
The exception is a BACKLOG row of its own once this lands (confirm in "Open questions").

## Not in M16

Left to later plans, each a BACKLOG row of its own once this one is done:

- The `<pre>`/`xml:space="preserve"` exception to hidden-whitespace row-hiding — see "Scope"
  above; needs ancestor-context plumbing through `view.rs`'s recursion, and `xml:space` handling
  does not exist anywhere in the tree yet.
- **Trailing comment** (detection, its own row-hiding, a query surface for the **Detail panel**,
  and Extent-awareness for `DeleteNode`/`Cut`, `MoveTo`, and `Move`'s own `mv`) — the user's own
  choice this round was to ship the smaller, independent whitespace-row-hiding gap first; Trailing
  comment is its own plan once this lands.
- Any change to `is_hidden_whitespace` itself, `Move`'s sibling-skip, or any `splice` shape —
  this plan only adds a *caller* of the existing helper inside `view.rs`; none of M7-M15's own
  behavior changes.

## File structure

```
crates/tagy-core/src/tree/
  view.rs   `push`: when `edit::is_hidden_whitespace(node)` is true, emit no row for it (it is
            always a Leaf, so there is nothing to recurse into either) instead of calling
            `view_row`/pushing unconditionally. Every other Node (Elements, non-whitespace or
            same-line-only or CDATA Text, Comments, Declarations) is unaffected.
crates/tagy-core/tests/
  intents.rs  New tests: a fixture with line-break indentation whitespace between siblings
              produces no row for it (Snapshot's `rows` and `total_rows` both reflect this); a
              same-line single space between two inline Elements still gets its own row (W7's
              "same-line spaces... show as content"); a whitespace-only CDATA Text Node still
              gets its own row (W7's CDATA exception, already true before this plan since
              `is_hidden_whitespace` already excludes CDATA — a regression guard, not new
              behavior).
```

## Task 1: hide the row in `view.rs`

**Files:** `crates/tagy-core/src/tree/view.rs`

- [ ] In `push`, check `crate::edit::is_hidden_whitespace(node)` first; if true, return without
      pushing a row (a hidden-whitespace Node is always `NodeKind::Leaf(LeafKind::Text { .. })`,
      so there are no children to recurse into either way).
- [ ] Update the module doc comment / `rows`'s own doc comment to say so (today's comment, "W5
      provisional, W8, W9", does not mention whitespace-row-hiding at all).

**Acceptance:** every M1-M15 `view.rs` unit test (`mixed_content_element_collapses_by_default`,
`element_only_children_expand_by_default`) still passes unchanged — neither fixture's assertions
depend on a whitespace row's presence or absence, so this is a pure addition from their
perspective.

## Task 2: tests

**Files:** `crates/tagy-core/tests/intents.rs`

- [ ] A fixture with ordinary pretty-printed indentation (a line-break whitespace Text Node
      between two sibling Elements): `Session::snapshot`'s rows no longer include a row for it;
      `total_rows` drops by exactly the hidden count versus counting every Node.
- [ ] A same-line case (`<b>a</b> <i>b</i>`, a single space with no line break between): the
      space still gets its own `ViewRowKind::Text` row.
- [ ] A whitespace-only **CDATA** Text Node (`<![CDATA[   ]]>`): still gets its own row — a
      regression guard on `is_hidden_whitespace`'s existing CDATA exclusion, not new behavior.

**Acceptance:** `cargo test -p tagy-core` green; `cargo test -p tagy-core -- --ignored` (corpus
conformance) green — row-hiding is Snapshot-only, serialization is untouched so round trips are
unaffected; `cargo check -p tagy-core --target wasm32-unknown-unknown` and `tests/no_fs_gate.rs`
still pass unchanged.

## Task 3: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md` (open and close this plan's row),
`docs/reference/ARCHITECTURE.md`, `docs/plan/README.md`

- [ ] `docs/reference/ARCHITECTURE.md`: note that `view.rs` now hides a hidden-whitespace Node's
      row (W7), and that the `<pre>`/`xml:space="preserve"` exception and Trailing comment stay
      deferred.
- [ ] Close this plan's BACKLOG row; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [ ] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1-M15's closing tasks.

## Build-order rationale

One file changes (`view.rs`), one caller of an existing helper — there is no new mechanism to
sequence ahead of it, unlike M9-M15's own shape/helper-then-caller order. Task 2-3 are the same
gate-and-paperwork shape as every prior plan's closing tasks.

## Open questions for the owner

- Confirm the M16 cut: content-only hidden-whitespace row-hiding, reusing `is_hidden_whitespace`
  unchanged; the `<pre>`/`xml:space="preserve"` exception and Trailing comment both deferred — see
  "Scope" and "Not in M16" above (Trailing comment deferral already confirmed this round).
- Confirm this is Snapshot/`view.rs`-only: no change to `is_hidden_whitespace`'s own definition,
  `Move`'s sibling-skip, or any `splice` shape in `edit.rs`.
- Confirm no new glossary entry is needed (**View row** already states the rule).
