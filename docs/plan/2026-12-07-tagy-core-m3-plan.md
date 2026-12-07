# tagy-core M3: Comment/Declaration content edits, RenameAttribute (XML)

Status: Draft — awaiting owner approval

**Goal:** finish the content-only editing surface **tagy-core** started in M2, still without
touching **Node** count or order: `EditComment` (a **Comment**'s text), `EditDeclaration` (a
**Declaration**'s body, keeping its delimiters intact), and `RenameAttribute` (an **Element**'s
Attribute name, keeping its value) — the one gap M2 left in the spec's own Attribute story ("add,
edit, rename, remove **Attribute**"; M2 shipped add/edit via `SetAttribute` and remove via
`RemoveAttribute`, not rename). All three reuse M2's **Edit pipeline** (`edit.rs`) and
`assert_same_shape_except` unchanged — no new mechanism, same reason M2's own three Intents could
share one: none of these adds, removes, or reorders a **Node**.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Edit pipeline, §The
Session seam, §Comments and Remark, §Declarations, §Testing Decisions. Follows on from
`docs/plan/2026-12-07-tagy-core-m2-plan.md` (M2, done) — read it first; this plan only lists what
changes.

**Terminology:** follows `docs/reference/glossary.md` — **Node**, **Leaf node**, **Comment**,
**Declaration**, **Attribute**, **Intent**, **Edit pipeline**, **Remark**, **Session**.

## Not in M3

Left to later plans, each a BACKLOG row of its own once this one is done:

- Insert/delete **Node**, **Wrap**/**Unwrap**, **Remark**/un-**Remark**, move, copy/cut/paste,
  search/filter. Every one of these can change **Node** count or order, which needs the spec's
  full "expected tree" comparison and new-ID assignment for added/removed **Nodes** — the biggest
  item M2 deferred, still deferred here. This plan's three Intents deliberately never do either.
- Undo/redo. Same reasoning M2 gave: clearer once insert/delete exist to pressure-test ID
  preservation across a **Node**-count change.
- Splitting `DeclarationKind` into XML declaration / PI / doctype / **Front matter** (M1's "Not in
  M1"). `EditDeclaration`'s body span is delimiter-based only (see Task 2); it does not need or
  add a kind-specific grammar.
- A dedicated PI-target span, so a PI's body excludes its target name. Left for whenever
  `DeclarationKind` is split (previous point) — see "Open questions".
- **Raw pane**, Apply/Cancel, two-way mapping, **Breadcrumb** — host-facing **Snapshot** fields,
  same deferral M1/M2 already documented.
- **Repair** and XML lenient parsing — still strict-only, same as M1/M2.
- The spec's partial reparse ("reparse only the smallest enclosing **Element**") — still whole-
  document, same as M2.
- Per-**Attribute** source spans — `RenameAttribute` rewrites the **Element**'s whole open tag,
  same coarse approach M2 accepted for `SetAttribute`/`RemoveAttribute`.
- Entity encoding/decoding on `EditComment`/`EditDeclaration` input — spliced in raw/undecoded,
  same convention as M2's `EditText`.
- HTML and Markdown parsers — still XML only.
- A `serde`/wasm wire contract for `Intent` — lands with `tagy-ffi`, same deferral M1/M2 made.
- **Detail panel**, **Breadcrumb**, **Problems** (O2), **Resource requests** (O3) — still deferred
  **Snapshot** fields, unchanged from M1/M2.
- **Front matter** — still N/A, XML has none.

## File structure

```
crates/tagy-core/src/
  tree/
    node.rs       Comment's existing `span` field loses its M2 `#[allow(dead_code)]` (now read
                  by EditComment). Declaration's existing `span` field is redefined to mean the
                  body only (excluding its opening/closing delimiter), the same convention
                  Text/Comment's `span` already uses — not a new field.
    project.rs    declaration() computes the body span from the rowan tree's own token ranges
                  (its opening delimiter literal and closing delimiter literal), the same style
                  Task 1 of the M2 plan used for Element's open_tag_span; no string arithmetic.
  session.rs      Intent gains EditComment(NodeId, String), EditDeclaration(NodeId, String),
                  RenameAttribute(NodeId, String, String); each reuses edit::apply and
                  assert_same_shape_except unchanged; no change to edit.rs.
crates/tagy-core/tests/
  intents.rs      + one success/refusal pair per new Intent, same shape M2 already established
```

## Task 1: `EditComment` Intent

**Files:** `crates/tagy-core/src/{tree/node.rs,session.rs}`

- [ ] Drop the `#[allow(dead_code, ...)]` on `LeafKind::Comment`'s `span` — M2 captured it but no
      Intent read it yet; this one does.
- [ ] `Intent::EditComment(NodeId, String)`: targets a **Comment**, replaces its text span with
      the given text. New text containing `--` is refused outright, before attempting a reparse
      (§Comments and Remark: a double-hyphen is never valid inside an XML comment, and letting it
      through could terminate the comment early mid-splice — the same "always wrong, checked
      before reparse" shape M2's CDATA `]]>` check used, not a new kind of mechanism).
- [ ] Targeting a non-Comment **Node** is a `Refusal`, not a panic.

**Acceptance:** a Session-level test edits a Comment's text and confirms `serialize()` changed
only that span; new text containing `--` is refused, `serialize()` unchanged; targeting an Element
is refused.

## Task 2: `EditDeclaration` Intent

**Files:** `crates/tagy-core/src/tree/{node.rs,project.rs}`, `crates/tagy-core/src/session.rs`

- [ ] In `project.rs`'s `declaration()`, compute the body span by locating the node's own opening
      delimiter token (`<?` for `XML_DECL`/`PI`, `<!DOCTYPE` for `DOCTYPE_DECL`) and closing
      delimiter token (`?>` or `>`) among its `children_with_tokens()`, the same way
      `open_tag_span` was derived in M2. Redefine `LeafKind::Declaration`'s `span` field to mean
      this body span (was the whole Node's span in M1/M2 — nothing outside this crate reads it
      yet, so redefining in place is safe; see the M2 plan's own note that `Node` is internal
      only).
- [ ] `Intent::EditDeclaration(NodeId, String)`: targets a **Declaration**, replaces its body span
      with the given text. The opening/closing delimiters are never part of the replaced span, so
      they always survive by construction (§Declarations: "must keep its delimiters intact") —
      no separate check duplicated outside that construction. Anything the new body breaks (e.g.
      an unescaped `?>` inside a PI body, ending it early) is caught the same way M2's
      `RenameTag`/`SetAttribute` catch an invalid name: the reparse fails or reparses into a
      different shape, so `edit::apply` refuses it.
- [ ] Targeting a non-Declaration **Node** is a `Refusal`, not a panic.

**Acceptance:** a Session-level test edits an XML declaration's body (e.g. the `version`/
`encoding` pseudo-attributes between `<?xml` and `?>`), a PI's body, and a doctype's body, each
confirming `serialize()` changed only that span and the surrounding delimiters are untouched; a
body edit that breaks the declaration's syntax is refused, `serialize()` unchanged.

## Task 3: `RenameAttribute` Intent

**Files:** `crates/tagy-core/src/session.rs`

- [ ] `Intent::RenameAttribute(NodeId, String, String)` (old name, new name): targets an
      **Element**, keeps the Attribute's existing value, changes only its name. Reuses
      `element_open_tag_parts`/`rewrite_open_tag` exactly as `SetAttribute`/`RemoveAttribute`
      already do — rewrites the Element's whole open tag, same coarse approach M2 accepted (see
      "Not in M3").
- [ ] Refused when the Node isn't an Element, the old name is not present, the new name is
      already present on the Element (name collision — see "Open questions"), or the new name is
      not a valid XML Name (caught by reparse, no separate validator — same precedent as
      `RenameTag`/`SetAttribute`).

**Acceptance:** a Session-level test renames an Attribute and confirms its value is unchanged,
`serialize()` changed only the target Element's open tag; renaming to a name already present on
the Element is refused; renaming an absent name is refused; an invalid new name is refused.

## Task 4: tests

**Files:** `crates/tagy-core/tests/intents.rs`

- [ ] Add Tasks 1-3's acceptance tests to the existing file, same shape as M2's own Intent tests
      (success + refusal pairs, the existing `changed_span` byte-diff helper reused as-is).

**Acceptance:** `cargo test -p tagy-core` green, including every M1/M2 test unchanged; `cargo
check -p tagy-core --target wasm32-unknown-unknown` and `tests/no_fs_gate.rs` still pass.

## Task 5: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md` (O8 → Done), `docs/reference/ARCHITECTURE.md`,
`docs/plan/README.md`

- [ ] `docs/reference/ARCHITECTURE.md`: add the three new Intents to the current-state module
      description; note Declaration's `span` now means its body.
- [ ] Close O8 in BACKLOG; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [ ] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1/M2's own last task.

## Build-order rationale

Task 1 needs no `project.rs` change (the Comment span already exists from M2) — the smallest
possible first step. Task 2 does the one piece of new parsing work this plan needs (a Declaration
body span) before its Intent, same order M2 used for spans-then-mechanism. Task 3 needs neither —
it is a third call site on M2's own open-tag-rewrite helpers. Tasks 4-5 are the same
gate-and-paperwork shape as M1's and M2's last two tasks.

## Open questions for the owner

- Confirm the M3 cut above — `EditComment`, `EditDeclaration`, `RenameAttribute` — is the right
  third slice, versus jumping straight to the bigger insert/delete/Wrap/Unwrap/Remark/move/
  copy-paste machinery (M2's "Not in M2" flagged that as the next large item; this plan picks the
  smaller content-only gap first, same "smallest next slice" reasoning M2 itself used).
- `EditDeclaration`'s body span is delimiter-based only (everything between `<?`/`<!DOCTYPE` and
  `?>`/`>`), so for a PI it includes the PI target name — editing the body can rename the PI's
  target as a side effect, since `DeclarationKind` does not split out a target field yet. Accept
  this for M3 (consistent with `DeclarationKind::Generic` not splitting kinds at all), or hold
  `EditDeclaration` for PI/XML-declaration until a dedicated target span exists?
- `RenameAttribute` refuses when the new name already exists on the Element. The alternative is to
  let it silently overwrite the colliding Attribute (dropping the old value) the way calling
  `SetAttribute` twice would — refusing keeps the Intent from quietly losing data, but say if
  silent overwrite is preferred instead.
- `EditComment`'s `--` pre-check mirrors M2's CDATA `]]>` pre-check. Confirm that precedent should
  repeat here (versus relying solely on reparse-and-compare, the same choice M2 made for
  `RenameTag`/`SetAttribute` names).
