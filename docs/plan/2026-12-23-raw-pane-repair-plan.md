# tagy-core M26 and tagy-tui 4: Raw pane and Repair

Status: Done 2026-12-23. Approved with the recommended answer to all three questions

**Goal:** see and edit the file as text, and open a file that is not well-formed: tagy shows each
error and a proposed change, and nothing is changed before the user accepts. This is step 5 of the
UI work, core and TUI together (BACKLOG O30). It also fixes a crash on deep nesting (O51).

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` stories 9-11, 50, 59-64, 72, "Raw pane
and two-way mapping" and "Files that do not parse"; approved design pages `03` and `06`; rules in
[ui-guide.md](../reference/ui-guide.md).

**Terminology:** no new entry. **Raw pane**, **Document buffer** and **Repair** are in the glossary.

**Not in this plan:** searching the text, wrapping long lines, the mouse, highlighting the syntax,
other **Source formats**.

## Raw pane

`x` in the tree shows the text in the tree's place. The **Breadcrumb** and the **Detail panel** stay
and follow the caret.

```text
┌────────────────────────────────────────────────────────────────────────────────┐
│ books.xml *                                                         tagy 0.0.0 │
│ catalog › book › price                                                         │
│ RAW PANE   changed                              4:29 │ DETAIL PANEL            │
│  <catalog>                                           │ tag       price         │
│    <book id="b1" lang="en">                          │ currency  USD           │
│      <title>Example</title>                          │                         │
│ ▎    <price currency="USD">19▏.99</price>            │                         │
│    </book>                                           │                         │
│  </catalog>                                          │                         │
│                                                      │                         │
│ esc apply or drop changes  ctrl+s apply and save  ctrl+z undo                  │
└────────────────────────────────────────────────────────────────────────────────┘
```

- `▎` in the margin marks the lines of the selected **Node**; `✖` marks a line with an error. Both
  can be read without color.
- `4:29`: line and column of the caret. `changed`: there are changes not applied yet.
- A long line is not wrapped; the text scrolls sideways.

| Key | Does |
|---|---|
| typing, `Enter`, `Backspace`, `Del`, paste | edits; `Enter` uses the file's line ending; `Tab` puts in a tab |
| arrows, `Home` `End`, `PgUp` `PgDn`, `Ctrl+Home` `Ctrl+End` | move the caret |
| `Shift` + those, or `Ctrl+Space` first | select text |
| `Ctrl+X` `Alt+W` `Ctrl+Y` | cut, copy, paste what was cut or copied |
| `Ctrl+A` `Ctrl+E` `Ctrl+W` `Ctrl+U` `Ctrl+K` | as in every field |
| `Ctrl+Z` `Ctrl+R` | undo, redo |
| `Ctrl+L` | shows **Trailing whitespace**: spaces as `·`, tabs as `→` |
| `Ctrl+S` | applies, then saves |
| `Esc` | goes to the tree; with changes, asks `a apply  d drop  esc keep typing` |
| `Ctrl+C` | quits; with changes, asks as today |

## Repair

A broken file opens here. So does an Apply whose text does not parse.

```text
┌────────────────────────────────────────────────────────────────────────────────┐
│ notes.xml is not well-formed                                        tagy 0.0.0 │
│ 2 ERRORS AND THE PROPOSED CHANGES                                              │
│ ✖ 4:12   <b> has no end tag                                                    │
│   - 4    <p>Hello <b>world</p>                                                 │
│   + 4    <p>Hello <b>world</b></p>                                             │
│ ✖ 9:12   the attribute value is not quoted                                     │
│   - 9    <p class=intro>Draft</p>                                              │
│   + 9    <p class="intro">Draft</p>                                            │
│                                                                                │
│ a accept: load it, not saved yet  d decline: edit the text  ↑↓ scroll  q quit  │
└────────────────────────────────────────────────────────────────────────────────┘
```

- **Accept** gives the tree. The file on disk stays as it is until the user saves.
- **Decline** shows the **Raw pane** with the typed or original text, the errors marked and the
  caret at the first one. The bottom row gives the reason for the line the caret is on. A file that
  has never parsed has no tree yet, so only the text can be edited.
- After an Apply, the document itself is untouched until **Accept**.

What tagy proposes:

| Error | Proposed change |
|---|---|
| no end tag | put it in before the end tag that closes the **Element** around it, or at the end |
| an end tag that closes nothing | take it out, or correct it when it is nearly the open **Element**'s name |
| an **Attribute** value without quotes, or without its closing quote | put them in |
| an **Attribute** without a value | give it its own name as value, as HTML does |
| the same **Attribute** twice | take out the second |
| no space between **Attributes** | put one in |
| `&`, `<` or `]]>` that is only text; a reference to a character XML does not allow | escape it |
| a character XML does not allow | take it out |
| `--` in a **Comment** | put a space between |
| spaces before the XML declaration; `<!doctype` | take them out; `<!DOCTYPE` |

Everything else gets **no proposal**, since any change would be a guess: an empty file, text or a
second **Element** beside the root, a **Comment**, CDATA section or **Declaration** that never ends.
The file then opens in the **Raw pane** at once, with the errors up to there marked.

## Behavior

1. **The document stays the only truth.** While the **Document buffer** differs from it, every
   **Intent** that edits the document, and showing the tree, is refused: "apply or cancel the
   changes to the text first". So a visible tree always is the text.
2. **Untouched text keeps its bytes.** The core replaces only the typed place, so mixed line endings
   and **Trailing whitespace** elsewhere stay as they are.
3. **Tree to text:** the caret goes to the start of the selected **Node** and its lines are marked.
   They are not selected as text: the next typed letter would replace them all.
4. **Text to tree:** the innermost **Node** around the caret is selected. In the indentation of a
   line it is the **Node** that starts on that line, so moving down a file goes from **Node** to
   **Node**. It pauses while there are unapplied changes.
5. **Apply** is one undo step. A **Node** whose text did not change keeps its ID, and so does every
   **Element** around a change if its tag is the same: otherwise one edit would close or reopen the
   tree up to the root. Everything else gets a new ID.
6. **Undo in the Raw pane** takes back typing first, step by step, and then the document's edits.
   Cancel drops the typing and its steps.
7. **Every proposal is checked:** the changed text must parse strictly, or there is no proposal.
8. **Without a terminal** a broken file still prints its first error and exits with 1, as today.

## Bug found while planning: O51

- **Symptom:** the release build stops with `stack overflow` (exit 134) on a well-formed file with
  18,000 nested **Elements** (16,000 opens), and on a broken one with 30,000 unclosed tags (20,000
  gives an error).
- **Cause:** `xml.rs` calls itself for each level: `element`, `content`, `content_item`. Several
  walks over the tree do the same.
- **Why now:** the same parser runs on Apply, where a crash would lose unsaved work, and unclosed
  tags are just what a broken file has.
- **Fix:** nesting deeper than 1,000 levels is an error with a reason, in files, inserts and Apply.
  It has no proposal. By comparison, libxml2 stops at 256 unless told otherwise.

## Speed

Measured 2026-12-23 on 10 MB with 388,354 lines (release, macOS arm64):

| What | Time |
|---|---|
| opening the file (`Session::load`) | 244 ms |
| typing a letter in `ratatui-textarea`, drawn, long lines wrapped | 129 ms |
| the same without wrapping | 34 ms |
| typing into one `String` and moving 388,354 line starts | under 1 ms |
| finding what changed between two texts | 4 ms |

- `ratatui-textarea` does not fit: it is slow, and it counts lines for scrolling only up to 65,535.
  At the end of this file it draws the wrong place. The **Raw pane** gets its own small editor; the
  fields in the **Detail panel** keep the widget.
- Typing, moving the caret, and Apply of a change in one place must stay under 50 ms.
- A change across the whole file, and opening a broken file, read everything again, two or three
  times. Expected: under one second on 10 MB. Task 6 measures it.

## Code

| File | Change |
|---|---|
| `crates/tagy-core/src/syntax/xml.rs` | the nesting limit; the parser can go on after an error and note the change that fixes it |
| `crates/tagy-core/src/repair.rs` (new) | errors, changes and their lines for the screen; the strict check |
| `crates/tagy-core/src/buffer.rs` (new) | the **Document buffer**: text, line starts, caret, typed steps, marked errors |
| `crates/tagy-core/src/edit.rs` | Apply: what changed, the smallest part to parse again, which IDs stay |
| `crates/tagy-core/src/session.rs` | **Intents** `ShowRaw`, `ShowTree`, `EditBuffer(range, text)`, `MoveCaret(offset)`, `Apply`, `Cancel`, `AcceptRepair`, `DeclineRepair`, `ToggleWhitespace`; `load` opens a broken file |
| `crates/tagy-core/src/snapshot.rs` | `raw` and `repair`, each with only the lines in the window the host asks for |
| `crates/tagy-tui/src/raw.rs` (new) | the caret's movement, text selection and keys |
| `crates/tagy-tui/src/app.rs`, `ui.rs`, `file.rs`, `main.rs` | the two screens, questions, hints, the list of keys |

One new direct dependency in `tagy-tui`: `unicode-segmentation`, so that the caret moves by whole
characters. `ratatui` already brings it in.

## Tasks

Each ends in one commit with its docs.

- [x] **1. Fix O51.** → verify: first reproduce both crashes on the built `tagy`; then both files
      give an error with line and column; 1,000 levels load, edit, undo and search in a debug build
      on a 2 MB stack.
- [x] **2. Core: Raw pane.** Rules 1-6; text that does not parse is refused with its error. →
      verify: tests first. Random text edits, each with Apply, undo and redo, give the same tree as
      a new load and distinct IDs; unchanged **Nodes** keep theirs; caret to **Node** and back on
      nested, mixed and CRLF files.
- [x] **3. Core: Repair.** Rule 7 and the table. → verify: a test for each row of the table and for
      each error without a proposal; every single-character deletion from the test files gives a
      proposal that parses, or none, and never a crash; the same on the W3C files that are not
      well-formed, with the share that gets a proposal reported.
- [x] **4. TUI: Raw pane.** → verify: key tests on the drawn screen, with wide characters, under 60
      columns and with `NO_COLOR`.
- [x] **5. TUI: Repair and broken files.** → verify: accept, decline, fix by hand, save; the file on
      disk does not change before a save; rule 8.
- [x] **6. Measure and finish.** The speed test also types, moves and applies in the **Raw pane**,
      and fails at 50 ms. In a terminal on 10 MB: open, edit the text, apply, undo, save, compare
      with the original; the same with a broken file. → `ARCHITECTURE.md`, `README.md`,
      `CHANGELOG.md`; close O30.

## Result

Measured 2026-12-23 on 10 MB (release, macOS arm64):

| What | Time |
|---|---|
| typing, moving, undo of typing in the **Raw pane** | under 3 ms |
| Apply and back to the tree | 29-44 ms |
| undo of an Apply | 21-36 ms |
| opening a broken file, up to the **Repair** screen | 0.2-0.3 s, also with 103,092 errors |
| accepting it | 0.3 s |

- Apply first took 65-84 ms, and 383 ms for a **Node** typed right before an end tag: the comparison
  put the shared `<` first, so the change seemed to be inside that tag and everything was parsed.
- A 10 MB file on one line with wide characters needs 0.26 s for a key near its end (BACKLOG O52).
- In a terminal: edit as text, apply, undo, save gives the original file byte for byte.
- Different from the plan: moving the caret selects a **Node** but opens the tree around it only when
  the tree is shown; in text the **Breadcrumb** ends at the text **Node**; an end tag that is nearly
  the open one's name is corrected instead of taken out.

## Risks

- **A proposal can be well-formed and still not what was meant.** A missing `</book>` in the middle
  is only noticed at the end of the file, so the end tag is put there and every later `book` lands
  inside the first. The error names the line of the open tag, the diff shows the change, and
  declining is one key.
- **One error can cause others.** The parser goes on as if the change had been made, so later errors
  are those that remain. Rule 7 catches a proposal that does not work out.
- **An own text editor** has many small cases: wide characters, tabs, CRLF, selection. It stays small
  by leaving out wrapping, search and the mouse.

## Questions for the owner

Each has a recommended answer, used in this plan.

1. **Can text that is not well-formed be saved?** **Recommended: no.** `Ctrl+S` applies first, and
   text that does not parse goes to the **Repair** screen instead of the disk. The cost: a badly
   broken file cannot be saved half fixed. The other answer is to allow it, after a question, for a
   file that was already broken on disk.
2. **Can accepting the Repair of a file that was just opened be undone?** **Recommended: no.** It is
   part of opening: nothing was saved, and quitting and opening again gives the choice back. Accepting
   one after an Apply can be undone. Story 50 says every accepted **Repair**, so the other answer is
   that undo goes back to the original text with its errors.
3. **Show each error together with its change?** **Recommended: yes**, as drawn above. Design page
   `03` has two lists, all errors over all changes; in a terminal that leaves few rows for each, and
   the user has to match them up.
