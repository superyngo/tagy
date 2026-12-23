# tagy-core M22: undo, redo, and edits that are safe to save

Status: Done — owner approved 2026-12-23, all five recommended answers

**Goal:** the core is ready for a host that edits and saves: undo and redo, a selection that always
lands somewhere sensible, and edits that keep the file's layout. This is the core half of step 3 of
the UI work (BACKLOG O28). The other half, editing and saving in `tagy-tui`, is O40 and gets its
own plan once this lands, as steps 1 and 2 did.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md`: stories 47, 50, 51; §Undo and redo;
§Node identity; §Lossless round trip; §Whitespace; §Trailing whitespace and Trailing blank lines.

**Terminology:** no new glossary entry. "Unsaved" is used as the glossary's **Document buffer**
entry already does: the document differs from disk.

## What was found

Checked 2026-12-23 by running the core. The first is a defect; the next two are shortcuts taken in
M2, M4 and M9 that were harmless while nothing could save.

### O41: after a structural edit, every content edit is refused

- **Symptom:** after `InsertNode`, `DeleteNode`, `Wrap`, `Remark` or `Move`, a `RenameTag` or
  `SetAttribute` on an unrelated **Element** fails with "the edit changed Node order or identity".
  Insert one **Node** in a file, and its text and **Attributes** can no longer be edited.
- **Layer:** `edit::apply`, used by the seven content **Intents**.
- **Cause:** `apply` reparses, and `project::project` numbers the **Nodes** 0, 1, 2… in document
  order. `assert_same_shape_except` then requires each new ID to equal the old one. That holds
  only until a structural edit leaves IDs out of document order.
- **Evidence:** all five **Intents** above, followed by both content edits: ten refusals out of ten.
  Every test in `tests/intents.rs` makes its content edit on a freshly loaded document, so none
  sees it.
- **Fix:** `apply` gives the reparsed **Nodes** the old IDs, in document order, before the check. A
  content edit never changes the number of **Nodes**; if the count differs, it is refused as now.
- **Check:** the ten cases as tests, failing first, and the random sequence in task 6.

### O42: inserting and deleting leave a mess

```text
start               insert <n/> after a    delete a
<r>                 <r>                    <r>
  <a/>                <a/><n/>               ← two spaces left on an empty line
  <b/>                <b/>                   <b/>
</r>                </r>                   </r>
```

The spec gives an inserted **Node** its sibling's indentation (story 47) and never lets tagy create
**Trailing whitespace**.

### O43: changing one Attribute rewrites the others

`<a k='1'   j="x"/>` becomes `<a k="1" j="2"/>` when only `j` changes. An open tag with one
**Attribute** per line, common in Android and XAML files, collapses into one line. If another
**Attribute** holds a `"`, as in `k='say "hi"'`, the edit is refused. The spec promises that quoting and
all other bytes stay.

## Behavior

### Undo and redo

- `Intent::Undo` and `Intent::Redo`. With nothing to undo or redo: refused with that reason.
- Every **Intent** that changed the text is one step, `Cut` and `MoveTo` included. One that leaves
  the text as it was makes no step. A new edit clears the redo steps.
- Undo restores the text byte for byte, every **Node** ID, and the selection before the edit; redo
  restores the selection after it. Folding is kept by ID, so it comes back too.
- `Snapshot` gains `can_undo`, `can_redo` and `unsaved`. The host calls `Session::mark_saved()`
  after writing the file. Undoing back to the saved state makes `unsaved` false again.

### Selection after an edit

| Edit | Selected afterwards |
|---|---|
| insert | the first inserted **Node** |
| delete, cut | if the selected **Node** is gone: next sibling, else previous, else the parent |
| **Wrap** | the new **Element**, so its tag and **Attributes** can be edited next |
| **Unwrap** | the first child, else as for delete |
| **Remark** | the new **Comment** |
| un-**Remark** | the first restored **Node** |
| move, content edits | unchanged |

"Sibling" means one with a **View row**. If the selection lands inside a closed **Element**, its
ancestors open, so the cursor is always visible.

### Inserting

- When the target starts its own line, the new **Node** gets a line of its own with the same
  indentation. When the target sits inside a line, as in `<b>a</b> <i>b</i>`, the text goes in as
  typed.
- Before and after respect the target's **Extent**: before its leading comments, after its
  **Trailing comment**, so no comment changes owner.
- Inside goes after the last child, with that child's indentation. In an empty parent such as
  `<a></a>`, markup gets a line of its own, one unit deeper than the parent. The unit is the
  difference between the first indented child in the file and its parent, or two spaces.
- Plain text goes in as typed. Only the first line of pasted markup is indented (spec, Paste).
- New lines use the line ending already around them, so a CRLF file stays CRLF.

### Deleting

When a **Node** and its **Extent** are alone on their lines, those lines go completely. Blank lines
above stay, since they belong to the **Node** before. Inside a line, delete works as now. Eleven
tests from M4 to M18 expect the leftover line and change with this.

### Attributes

- Only the changed **Attribute**'s bytes change: its value, its name, or, on removal, the
  **Attribute** and the space before it.
- A value keeps its quote character. If the new value contains it, the other one is used. If it
  contains both, the edit is refused with that reason.
- A new **Attribute** goes last, separated like the one before it, so a one-per-line tag stays so.
- Values stay raw source text: `&` is typed as `&amp;`, and a bare `&` is refused, as now.

## Code

| File | Change |
|---|---|
| `src/history.rs` (new) | `History`: steps, position, saved position |
| `src/session.rs` | one `commit(text, nodes, selected)` replaces the 13 places that store a result; `Undo`, `Redo`, `mark_saved`; insert, delete and **Attribute** texts |
| `src/edit.rs` | IDs in `apply`; the leftover whitespace joins its neighbor and keeps its ID in the existing `blank_trim_shape` and `merge_boundary_text` |
| `src/snapshot.rs` | three fields |

- A step holds the changed text, before and after; the changed stretch of the document-order ID
  list, before and after; and both selections. `commit` finds both stretches by comparing old and
  new from each end. So it needs no knowledge of the **Intents**, a later Apply or **Repair** needs
  no new code, and a step is as small as the change.
- Undo puts the old text back, reparses, and hands out the stored IDs in document order: the same
  function that fixes O41.
- **Attribute** positions are found when needed, by parsing the one open tag. Nothing is added to
  every **Node**.

## Speed

Measured 2026-12-23, release, macOS arm64, one `SetAttribute`, median of 9:

| File | Time |
|---|---|
| 100 KB | 3 ms |
| 1 MB | 28 ms |
| 10 MB | 294 ms |

Undo and redo reparse too, so expect the same. The 50 ms target therefore holds up to about 1.7 MB.
Typing in a field does not go through the core, so on 10 MB the wait comes once, on Enter. O33 (reparse
only the edited part) stays its own plan, recommended after step 3: it replaces how `edit.rs` works
inside, and the tests from this plan will guard it.

## Not in this plan

- Editing and saving in the TUI: O40.
- Recorded together as O44: inserting inside `<a/>` (still refused); re-indenting on `MoveTo`;
  **Wrap** on several siblings; the automatic **Wrap** when an **Attribute** is added to text. The
  TUI step needs none of them: it moves with `Move`, and into another parent by cut and paste.
- O34, O36.

## Tasks

- [x] **1. O41.** → verify: the ten cases fail before and pass after; all other tests unchanged.
- [x] **2. `commit` and history.** → verify: for every **Intent** on a mixed document, undo gives
      back the text, IDs, rows and selection, and redo the edited ones; a new edit clears redo; an
      edit that changes nothing makes no step; `unsaved` across save, undo, redo, and a new edit
      after undoing past the save.
- [x] **3. Selection.** → verify: one test per table row, plus delete of the last and the only
      child, a neighbor without a row, and an insert into a closed **Element**.
- [x] **4. Insert and delete whitespace.** → verify: before, after, inside; first, middle, last,
      only child; empty parent; inline content; leading and **Trailing comments**; blank lines
      above and below; tabs; CRLF. After each: no new **Trailing whitespace**, and insert then
      delete gives back the original bytes, except in an empty parent.
- [x] **5. Attributes.** → verify: add, edit, rename and remove on a tag with mixed quotes and one
      **Attribute** per line change only the bytes named above; both quote cases; self-closing tags.
- [x] **6. Random sequence.** Several hundred edits of every kind from a fixed seed on a small
      mixed document. → verify: after each, loading the text afresh gives the same tree; undoing all
      gives the original bytes and IDs; redoing all gives the final ones.
- [x] **7. Close.** Time undo on 10 MB; run `tagy` on a file as a check that reading still works.
      `ARCHITECTURE.md`, `CHANGELOG.md`, plan index; close O28, O41, O42, O43. Tests, clippy and
      format clean for both crates; wasm build. One commit for O41, one for the rest.

## As built

- One `removal_shape` replaces `blank_trim_shape` and `merge_boundary_text`, instead of growing both.
- A step is also recorded when only IDs change: moving a **Node** past an identical one leaves the
  text as it was, and later undo steps would hand out the wrong IDs without it.
- After a target that starts its line but shares it, as in `<a/><b/>`, an insert stays inline.
- `Move` lost the IDs, and so the selection, when one side had leading comments and the other a
  **Trailing comment**. It now puts them back.
- Nineteen expectations changed in existing tests, not eleven: thirteen for delete and cut, three
  for insert, three for **Attributes**. One selection test changed as well.
- Undo on 10 MB takes 273 ms, on 1 MB 27 ms (release, macOS arm64, median of 9).
- The random sequence leaves out **Comments**: it found that moving a **Node** next to one can
  panic. That is older than this plan, and is O45, as is a delete that takes the previous **Node**'s
  **Trailing comment**. O46 is a related gap.

## Questions for the owner

Each has a recommended answer, used in this plan.

1. **Split step 3: core now, TUI editing and saving next (O40)?** Recommended: yes.
2. **Fix O41 as diagnosed above?** Recommended: yes; editing is unusable without it.
3. **Delete removes the whole line**, instead of the empty line accepted in M4 and M9?
   Recommended: yes.
4. **Attribute edits leave the other Attributes alone**, instead of the rewrite accepted in M2?
   Recommended: yes.
5. **Speed on large files (O33) after step 3?** Recommended: yes. The alternative is before O40; then
   editing starts later, but is quick on 10 MB from the first day.
