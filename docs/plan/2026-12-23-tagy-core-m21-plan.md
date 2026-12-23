# tagy-core M21: Snapshot for a tree view

Status: Draft — awaiting owner approval

**Goal:** `Session::snapshot` returns everything a read-only tree screen draws: which rows open and
close, the selection, the **Breadcrumb**, and the **Detail panel** content. This is step 1 of the
UI work (BACKLOG O26); step 2 (`tagy-tui`, read-only) builds on it and needs nothing else from the
core.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` §The Session seam (Snapshot),
§Breadcrumb, §View rows and collapse, stories 79 and 82-84; approved layout (O5)
`design/system/pages/00`, `01`, `04`.

**Terminology:** no new glossary entry.

## What is missing today

- `ViewRow` does not say whether a row can open or is open, so a host cannot draw `▸`/`▾`.
- The selection is only on `Session::selected`. It is not in the **Snapshot**, has no row number,
  and still returns the old id after that **Node** is deleted.
- **Attributes** reach a host only joined into the row text, not as a key-value table.
- There is no **Breadcrumb**.
- `view::rows` copies the text of every row, then `snapshot` keeps only the window. Measured
  2026-12-23 on a generated 10 MB XML file with 236,956 rows (release build, macOS arm64):
  `snapshot(0..40)` takes 25 ms (median of 11). That is half of the spec's 50 ms budget, spent on
  every key press.

## Shape

```rust
pub struct Snapshot {
    pub rows: Vec<ViewRow>,
    pub total_rows: usize,
    pub selection: Option<Selection>,   // None: nothing selected, or that Node is gone
}

pub struct ViewRow {
    pub id: NodeId,
    pub depth: u32,
    pub kind: ViewRowKind,
    pub text: String,
    pub fold: Option<Fold>,             // None: nothing to open
}

pub enum Fold { Expanded, Collapsed }

pub struct Selection {
    pub id: NodeId,
    pub row: Option<usize>,             // index among all rows; None while a collapsed ancestor hides it
    pub breadcrumb: Vec<Crumb>,         // root first, selected Node last
    pub detail: Detail,
}

pub struct Crumb { pub id: NodeId, pub label: String }

pub struct Detail {
    pub body: DetailBody,
    pub trailing_comment: Option<String>,
}

pub enum DetailBody {
    Element { tag: String, attributes: Vec<(String, String)> },
    Text { content: String, cdata: bool },
    Comment { content: String },
    Declaration { kind: DeclarationKind, body: String },
}
```

Rules:

- **`fold`** is `Some` only for an **Element** with at least one child that is not hidden
  whitespace. `<a/>`, `<a></a>` and an `<a>` holding only a line break get no triangle.
- **`Crumb::label`** is the tag for an **Element**; a **Leaf node** gives `text`, `comment` or
  `declaration`.
- **`trailing_comment`** is filled for every **Node** kind, not only an **Element** as the spec
  says. In `<p><b/>hello <!--c--> world</p>` the comment belongs to the **Text node** `hello ` and
  has no row, so a panel that showed it only for **Elements** would hide it.
- **`Declaration::body`** excludes the delimiters: it is exactly what `EditDeclaration` replaces.
- **Collapsing an ancestor of the selected Node** moves the selection to the collapsed **Element**,
  so the cursor never disappears. This changes `ToggleCollapse`.

`dispatch` keeps returning `Result<(), Refusal>`. A host calls `snapshot(range)` after it, because
only the host knows its visible range.

## Not in M21

- Where the selection goes after a delete, insert or cut: step 3, with undo. Until then deleting
  the selected **Node** leaves `selection: None`.
- **Raw pane** state, **Problems**, **Resource requests**, unsaved state: later steps.
- `serde` on these types: step 6 (`tagy-ffi`), the first host that needs it.
- Row text such as `<p …>` or `<!-- … -->` around the core's text: step 2 decides it.
- Expanding ancestors when a hidden **Node** is selected: search and the **Raw pane** caret need
  it, not this step.
- Edit speed. One `SetAttribute` on the same 10 MB file takes 288 ms (median of 5) because every
  edit reparses the whole document; BACKLOG O33.
- The second of two comments on one line (`<a/><!--1--><!--2-->`) has no row and no query returns
  it. Existing M17 behaviour, BACKLOG O34; M21 neither fixes nor worsens it.

## File structure

```
crates/tagy-core/src/
  tree/view.rs  `rows` returns light rows (Node reference, depth, fold) instead of owned text;
                `ViewRow` is built only for rows inside the window. New `Fold`.
  snapshot.rs   The types above.
  session.rs    `snapshot` fills them; `ToggleCollapse` moves a hidden selection; `selected`
                removed, replaced by `Snapshot::selection`.
  lib.rs        Exports.
crates/tagy-core/tests/
  snapshot.rs   New; `intents.rs` is already 2,547 lines and covers edits.
  roundtrip.rs  Its one `session.selected()` assertion reads the Snapshot instead.
```

## Task 1: rows

- [ ] `view::rows` returns light rows; `snapshot` builds owned rows for the window only.
- [ ] `ViewRow::fold`.
- [ ] Tests: expanded, collapsed, and no fold for a self-closing **Element**, an empty one, one
      holding only a line break, and every **Leaf node**; `fold` flips after `ToggleCollapse`.

**Verify:** existing tests pass; view unit tests are adjusted only for the new row type. Re-run the
10 MB measurement above and record the new number here.

## Task 2: selection, Breadcrumb, Detail panel

- [ ] `Snapshot::selection`; remove `Session::selected`.
- [ ] `ToggleCollapse` moves the selection when it hides the selected **Node**.
- [ ] Tests: nothing selected; each **Node** kind's `detail`; **Attributes** in source order;
      `trailing_comment` on an **Element** and on a **Text node**; **Breadcrumb** labels and ids
      down to a **Leaf node**; `row` counts all rows, not the window; collapse moves the selection;
      a deleted **Node** gives `None`; an unrelated edit keeps the selection (story 76).

**Verify:** new tests pass, and none of these calls changes `serialize()`.

## Task 3: docs and commit

- [ ] `examples/smoke.rs` prints the fold mark, so the result can be checked on a real file.
- [ ] `docs/reference/ARCHITECTURE.md`, `CHANGELOG.md`, `docs/plan/README.md`; close O26.
- [ ] All commands in `docs/reference/development.md` pass, clippy clean.

**Verify:** run `smoke` on `tests/fixtures/basic.xml` and on one real XML file, and read the output.

## Open questions for the owner

1. **Collapse hides the selection:** move it to the collapsed **Element** (recommended), or keep
   the selected **Node**'s row visible inside the collapsed **Element**, which the `tui-components`
   tree spec does? Moving is simpler and makes "collapsed" always mean collapsed.
2. **Declaration in the Detail panel:** body only (recommended; matches the spec text and
   `EditDeclaration`), or with `<?` and `?>` as design page `04` draws it? With body only, page
   `04` gets a one-line correction when the web host starts.
3. **`trailing_comment` for every Node kind**, beyond the spec's **Element** only: approve?
