# tagy-tui 2: edit and save

Status: Done — approved 2026-12-23, all three questions as recommended

**Goal:** change an XML file in `tagy` and save it: edit values, add, delete, move, **Wrap** and
**Remark** **Nodes**, undo and redo, and never lose work by accident. This is step 3 of the UI work,
TUI half (BACKLOG O40). The core has the **Intents** already.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` stories 6-8, 22, 23, 25-27, 29, 32,
34, 42-46, 48-52, 55, 56; approved design pages `04`, `05`, `07`; rules in
[ui-guide.md](../reference/ui-guide.md), mainly the text field, dialog and key hint entries; prior
art `confy-tui` for keys and saving.

**Terminology:** no new glossary entry. "Field" below is the box the user types in.

## What was found

Checked 2026-12-23 by running the core at `42b2ba0`.

| Typed by the user | Today | Planned |
|---|---|---|
| Text `a < b` | `expected a name (at byte 40)`; the byte is in the whole file | `write < as &lt;` |
| Text or value `a & b` | `'&' must start a character or entity reference (at byte 40)` | `write & as &amp;` |
| Empty text | `the edit changed the number of sibling Nodes` | `text cannot be empty; delete it instead` |
| Text `<b>q</b>` | the same message | `write < as &lt;`, or insert a **Node** |
| Tag or **Attribute** name `a b`, `1a`, empty | three parser messages with a byte | `not a valid name: 'a b'` |
| Insert `hello` between **Elements** | `the edit changed an untouched Node's tag, …` | says that plain text joins the text next to it, so edit that text |
| Un-**Remark** of plain words | `the edit produced fewer Nodes …` | `this comment holds no markup` |
| Comment ending in `-` | `'--' is not allowed … (at byte 85)` | `a comment cannot contain -- or end in -` |

Also: `Detail::trailing_comment` has no ID, though the core edits and deletes a **Trailing comment**
correctly when given one. Deleting it leaves the space before it at the end of the line.

## Screens

Editing an **Attribute** value. The field opens in place in the **Detail panel**; the tree stays:

```text
┌────────────────────────────────────────────────────────────────────────────────┐
│ books.xml *                                                         tagy 0.0.0 │
│ catalog › book                                                                 │
│ DOCUMENT TREE                                       │█DETAIL PANEL█████████████│
│ ▾ <catalog>                                         │ tag    book              │
│░  ▾ <book id="b1" lang="en">░░░░░░░░░░░░░░░░░░░░░░░░│ id     b1                │
│     ▸ <title>                                       │ lang   [en-GB▏         ] │
│     ▸ <price currency="USD">                        │ + Attribute              │
│                                                     │                          │
│                                                     │ <!-- first print -->     │
│                                                     │                          │
│ enter save  esc cancel                                                         │
└────────────────────────────────────────────────────────────────────────────────┘
```

Inserting. `Tab` changes the place; a refusal shows under the field and the text stays:

```text
│ DOCUMENT TREE                                       │█INSERT AFTER <book>██████│
│ ▾ <catalog>                                         │ <book>                   │
│░  ▾ <book id="b1" lang="en">░░░░░░░░░░░░░░░░░░░░░░░░│   <title>New▏            │
│     ▸ <title>                                       │                          │
│     ▸ <price currency="USD">                        │ ! expected </title>,     │
│                                                     │   found end of text      │
│ enter save  ctrl+j new line  tab place  esc cancel                             │
```

Quitting with unsaved changes, asked on the bottom row:

```text
│ books.xml has unsaved changes.  s save and quit  d discard  esc stay           │
```

- `*` after the file name means unsaved. It goes away when undo leads back to the saved state.
- A notice (`saved`, `copied`, a refusal without a field) takes the bottom row until the next key.
- Under 60 columns the field shows in the one region, as the **Detail panel** does now.

## Keys

New keys only. The letters follow confy where it has the same action.

| Key | Tree | Detail panel |
|---|---|---|
| `e`, `Enter` | edit: text, **Comment**, **Declaration** body, or an **Element**'s tag | edit the selected line |
| `↑` `↓` | | choose a line, on an **Element**; other kinds scroll as now |
| `n` | | rename the **Attribute** |
| `a` | insert a **Node**: after, inside or before | add an **Attribute**: name, then value |
| `d`, `Del` | delete the **Node** | delete the **Attribute** or **Trailing comment** |
| `K` `J` | move up, down among its siblings | |
| `t`, `T` | **Wrap** in a tag; **Unwrap** | |
| `r` | **Remark**; on a **Comment**, un-**Remark** | |
| `c` | copy as markup | |
| `v` | insert what was copied: opens the insert field with it | |
| `z` `y` | undo, redo | same |
| `w`, `Ctrl+S` | save | same |
| `?` | list of all keys | same |

In a field: `Enter` saves, `Ctrl+J` or `Alt+Enter` breaks the line (not in names and tags),
`Esc` or `Ctrl+C` cancels. `←` `→`, `Home` `End`, `Ctrl+A` `Ctrl+E`, `Ctrl+W`, `Ctrl+U`, `Ctrl+K`
work as in a shell; `Ctrl+Z` undoes typing. Other letters are text, so `q` cannot quit there.

Deleting asks nothing: `z` brings it back. `q` and `Ctrl+C` outside a field ask only when there are
unsaved changes.

## Behavior

1. **Text is source text.** The field shows `&amp;`, as the tree does, and what is typed is what is
   written (question 1).
2. **No change, no edit.** `Enter` on an unchanged field makes no undo step.
3. **Line endings.** A new line typed in a CRLF file is written as CRLF.
4. **Pasting from the terminal** goes into the field whole. A line break in it does not act as
   `Enter`; in a name or tag it is refused. Outside a field a paste does nothing.
5. **A refusal keeps the field open** with the text and the reason.
6. **Copy** also goes to the system clipboard through the terminal (OSC 52). Some terminals ignore
   it; copying inside `tagy` works everywhere.
7. **Saving** writes a temporary file beside the target and renames it over, so a crash cannot leave
   half a file. It keeps permissions and the byte-order mark, and writes through a symbolic link.
   - A failed save says why and the document stays unsaved.
   - A read-only file is refused; the rename would otherwise get around it.
   - When the file changed on disk since it was opened or saved, `tagy` asks:
     `books.xml changed on disk.  o overwrite  esc cancel`.

## Code

| File | Change |
|---|---|
| `crates/tagy-core/src/snapshot.rs` | `Detail::trailing_comment` becomes `Option<TrailingComment { id, content }>` |
| `crates/tagy-core/src/session.rs`, `edit.rs` | the messages above; deleting a **Trailing comment** takes the space before it |
| `crates/tagy-tui/src/file.rs` (new) | reading and writing, byte-order mark, changed on disk; moved out of `main.rs` |
| `crates/tagy-tui/src/field.rs` (new) | the field: what it edits, its keys, line endings; around `ratatui-textarea` |
| `crates/tagy-tui/src/app.rs` | modes (browse, field, question, key list), the selected **Detail panel** line, new keys |
| `crates/tagy-tui/src/ui.rs` | drawing the field, notices, questions, the key list; hints per mode |
| `crates/tagy-tui/src/main.rs` | paste events on and off, also after a panic |

`App` still keeps no copy of the document: every edit is one **Intent**, then one **Snapshot**.

New dependencies in `crates/tagy-tui/Cargo.toml`:

```diff
+ratatui-textarea = "0.9"   # wrapping text field with its own undo; MIT
+tempfile = "3"             # saving, as confy-tui does
+crossterm = { version = "0.29", features = ["osc52"] }   # already in the tree through ratatui
```

## Tasks

Each ends in one commit with its docs. After task 2 the program is usable.

- [x] **1. Core.** Tests first for each row of the table and for the **Trailing comment**.
      → verify: tests fail, then pass; the random edit sequence passes; wasm builds.
- [x] **2. Edit values, undo, save, quit.** `e`, `n`, `a` and `d` in the **Detail panel**, `z`, `y`,
      `w`, the two questions. → verify: key tests on the **Snapshot** and the drawn screen; file
      tests for the byte-order mark, CRLF, permissions, symbolic link, read-only, a failed write and
      a file changed on disk; saving without an edit gives the same bytes.
- [x] **3. Change the structure.** `a`, `d`, `K` `J`, `t` `T`, `r`, `c` `v` in the tree, and `?`.
      → verify: key tests for each, refusals included, and each followed by `z`.
- [x] **4. The real program.** Drive the release build in a terminal at 80x24 and 50x15: edit,
      paste several lines, save, compare the file with `diff`, quit with and without saving; Chinese
      text in the field; the time of one edit on the 10 MB file. `README.md`, `ARCHITECTURE.md`,
      `development.md`, `CHANGELOG.md`, close O40.

## Not in this plan

- **Moving to another parent, and cutting** (stories 53, 55). `MoveTo` does not re-indent yet, and
  cut then paste would lose the **Node**'s comments. Both belong to O44 (question 2).
- **Inserting inside `<a/>`.** The core refuses it (O44); the message says to use `<a></a>`.
- **Selecting several Nodes**, so **Wrap** and **Remark** take one (O44).
- **Speed on very large files.** An edit on 10 MB took 288 ms in the core when last measured (O33).
- Search (O29), **Raw pane** (O30), mouse (O37), an external editor.
- A field moves by character, not by what the eye sees as one: some emoji and accents take two
  presses. This comes with `ratatui-textarea`.

## Questions for the owner

1. **Should `<` and `&` be typed as `&lt;` and `&amp;`?** Recommended: yes, with the clear refusal
   above. The field then shows exactly what is in the file, as the tree does. Turning them into
   entities for you is friendlier for prose, but `&amp;` already in the text becomes ambiguous.
2. **Leave out cut (`x`) for now?** Recommended: yes. `K` `J` and copy cover reordering and reuse,
   and cut comes with O44, where the comments go along. Otherwise `x` works now but drops them.
3. **`Enter` saves the field, `Ctrl+J` breaks the line?** Recommended: yes; most values are one line,
   and `Enter` then means the same in every field. The other way is `Enter` for a new line and
   `Ctrl+S` to save in text and **Comments**.

## Owner's check in a real terminal

On a copy of an XML file, in the terminal you normally use:

1. `enter` on a text, type Chinese with your input method: its window opens at the cursor.
2. Copy three lines elsewhere and paste them into that field: nothing is saved until `enter`.
3. `c` on a **Node**, then paste in another program. Some terminals ignore this; `v` works anyway.
4. Change something, `w`, and compare with the original: only that changed.
5. Change something, `q`: it asks. Try `esc`, then `d`.
6. `?` at your usual window size.

## Result

2026-12-23. All tests of both crates pass, with clippy, format and wasm clean. The release build ran
in `tmux` at 80x24 and 50x15 on a file with a byte-order mark, CRLF and Chinese text: only the edited
places differ in the saved file. A read-only file, and one changed by another program, were not
overwritten unasked. Copy reached the terminal's clipboard.

On a 10 MB file moving around takes what it did before (medians under 45 ms); an edit takes about
0.4 s from key to screen, an undo 0.3 s (O33).

Differences from the plan:

- A **Leaf node** with a **Trailing comment** also has lines to choose, so its comment can be edited.
- `+ Attribute` shows only while the **Detail panel** has the focus.
- The core also exports `check_name`, so a bad **Attribute** name is refused before its value is asked.
- A move that would join two texts, found while driving the real program, has its own message.
- A read-only file is found by trying to open it for writing, not by its permission bits.
