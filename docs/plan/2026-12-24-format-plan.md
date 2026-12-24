# tagy-core M30: Format

Status: Done; approved 2026-12-24, with the recommended answer to all three questions

**Goal:** re-indent an XML document, or the selected part of it, on command (BACKLOG O60).

**Source of truth:** stories 1-13 and 15 in the [Format and Lint spec](../spec/2026-11-30-format-and-lint.md), with
its sections "Format style" and "What Format changes".

**Not in this plan:** HTML and Markdown (O63, O64), so stories 10, 11 and 14 only as far as they are true of XML;
**Lint** (O61); a style file of tagy's own and finding the file's style (W17); wrapping long **Attributes**.

## What happens today

There is no **Format**: no **Intent**, no key, no menu item. Nothing reads `.editorconfig`.

## Keys

| Key | Does | On the web page also |
|---|---|---|
| `F` | formats the whole document | a way to reach it by touch, set in the design |
| `=` | formats the selected **Nodes** | menu item |

Both keys are free in both hosts. `=` re-indents in vim too.

## Behavior

1. **One child per line.** In an **Element** that holds no text but white space, each child gets a line of its own,
   one level deeper than its parent. **Comments** and **Declarations** count as such children; the spec names only
   **Elements**. A **Trailing comment** stays on its line.
2. **Left as it is:** the inside of **Mixed content**, `xml:space="preserve"` until an inner `default`, **CDATA**, and
   the inside of **Comments** and **Declarations**. **Attributes** stay as written.
3. **Spaces at line ends** go away everywhere else, in a text too, as the spec says. Blank lines stay, but empty.
4. **A part** starts from the indentation its first line has now. Only bytes inside it change.
5. **Style:** two spaces, or what `.editorconfig` says in `indent_style`, `indent_size` (also `tab`, with
   `tab_width`) and `end_of_line`. The host reads the file; the core gets the values.
6. **One undo step.** Every **Node** keeps its ID, so the selection and the closed rows stay. When nothing would
   change there is no undo step, and the host says so.
7. **Safe.** The new text is parsed and compared with the old tree. When more than white space differs, it is refused
   and the document stays.

## Questions for the owner

| # | Question | Recommended |
|---|---|---|
| 1 | A browser gives a page only the file that was chosen, never the `.editorconfig` beside it. What does the web page use? | Two spaces and the file's own line ending. The terminal reads `.editorconfig` |
| 2 | A file indented by four spaces or tabs, without `.editorconfig`: the spec says **Format** makes it two spaces. Inserting a **Node** already follows the file's own indentation. | Follow the file's own, and two spaces only when it has none. This brings a part of W17 forward and changes the spec |
| 3 | `end_of_line` differs from the file. Change every line ending, or only those in the parts **Format** may touch? | Every one, when the whole document is formatted: a file with both kinds is worse, and XML reads them the same. For a part, keep the file's own |

## Tasks

Each ends with its tests, documents and one commit.

- [x] **1. The core.** The **Intent** for the document and for the selected **Nodes**, with rules 1 to 4, 6 and 7.
      Verify: a test for each rule, with CRLF, tabs and a file on one line; on generated documents only white space
      differs, IDs stay, a second **Format** changes nothing, and undo gives the same bytes.
      *With 10 MB (three kinds of file, four runs, one far slower run left out): the whole document takes 0.4 to
      0.6 s, its undo and redo 0.3 to 0.5 s; one that is formatted already 0.06 s or less; one small **Element**
      under 0.04 s. The file's own indentation is the one most children have, as a file that needs **Format** can
      begin with a wrong one.*
- [x] **2. The style.** Rule 5: a way to give the values to the **Session**, and reading `.editorconfig` in the
      terminal, up through the folders to `root = true`. Verify: tests with sections that match and do not match.
      *`ec4rs` 1.2.0 reads the files: the only maintained one with a stable release and no dependency of its own. It
      reads `[!a]`, one character after `!`, as `a`; fixed in its 2.0, which is not released yet (O68). With tabs and
      CRLF in place of the file's own, 10 MB take 0.5 s or less.*
      *What the file does not say is as the file itself has it: `indent_size` alone does not turn tabs into spaces.
      `end_of_line = cr`, a size of 0 and one above 255 count as not said. `.editorconfig` is read when the file is
      opened; a line in it that cannot be read ends that `.editorconfig`, without a message.*
- [x] **3. The terminal.** `F`, `=`, the list of keys, both languages. Verify: tests, and by hand in `tmux`.
      *The tree shows no white space, so a **Format** that is done says "formatted". `F` works from the **Detail
      panel** too; `=` only in the tree, as the other keys for a whole **Node**.*
- [x] **4. Design.** Where both stand on the web page, on the design pages. Verify: screenshots.
      **The owner approves before task 5.**
      *Drawn: `design/system/pages/12-format.tsx`, and `=` in the menus of page 10. Of three places for the
      whole document the owner chose a word in the tree's title row (2026-12-25). The top row was no choice, as it is
      full on a phone (O69).*
- [x] **5. The web page.** The **Intents** are in `web/src/types.ts` since task 2, as a test asks for them. Verify: tests in both browsers.
- [x] **6. Finish.** Measure with 10 MB; documents; close O60; push, and check the public page.
      *With 10 MB on the web page, half of the **Elements** on one line, medians in Chrome and Firefox: the whole
      document 0.39 and 0.42 s, its undo and redo 0.32 to 0.35 s, one that is formatted already 53 and 65 ms, one
      **Node** 30 ms. The older actions are as before.*

## Decided on the way

- **Speed** (2026-12-24): the owner accepts the times of task 1.
- **A text of several lines** keeps its lines where they are when its **Element** moves, so its end tag can stand at
  another depth than its start tag. White space in a text is content; the owner chose to leave it (2026-12-24).

## Risks

- **Speed.** A **Format** of the whole document parses all of it again. Edits of that size took 0.3 to 0.4 s with
  10 MB, so the 50 ms target will likely not hold for it. It is measured in task 1, and the owner decides with the
  number.
- **`.editorconfig` patterns** (`*.{xml,svg}`, `[!a]`) need a parser. Task 2 first looks for a small maintained crate
  and says which one before adding it.
