# Syntax colors in the tree and the Raw pane

Status: In progress

**Goal:** tags, names, values and marks have their own colors, in the tree and in the **Raw pane**, for XML, HTML and
Markdown, in the web page and the terminal (BACKLOG O76).

**Decided by the owner, 2026-12-30:** colors by syntax first, by meaning later. The owner approves this plan and the
design page before any code. When done it is pushed at once, to be tried on the public page.

**Design page:** `design/system/pages/16-syntax-colors.tsx`, with three palettes for the web page. The terminal is the
same for all three.

**Not in this plan:** colors by meaning; colors of the languages inside, such as CSS, JavaScript or a code block of
Markdown; the **Detail panel**, the **Problems list** and a **Repair**; a light theme; colors chosen by the user.

## Questions for the owner

Answered 2026-12-30: palette **A**, brighter comments in italics, no switch; the plan is approved.

1. Which palette: **A** calm (recommended), **B** strong, or **C** few colors?
2. May comments in the tree of the web page become brighter? Today their contrast is 3.0, and 2.2 on the selected
   row; text needs 4.5. Recommended: yes, with the color `muted` (6.8 and 5.0) and in italics.
3. No switch to turn the colors off: recommended, as nobody asked for one. In the terminal `NO_COLOR` turns them off,
   as today.

## Behavior

1. What has a color:

   | Kind | XML and HTML | Markdown |
   |---|---|---|
   | tag | the name of a tag | the text of a heading, also bold |
   | name | the name of an **Attribute** | the language of a code block |
   | value | the value, with its quotes | code, the address of a link |
   | mark | `<` `>` `</` `/>` `=` | `#` `*` `_` `-` `>` `[` `]` and the fence of a code block |
   | comment | a comment | a comment |
   | declaration | a **Declaration**, the marks of a CDATA section | **Front matter** |

   All other text stays as it is.
2. The tree shows Markdown as **Elements** with **Attributes**, so its rows have the colors of the left column.
3. What says more stays above the colors: a found text, the background of the selection, the sign of a **Problem** or
   an error, the marks of white space. In the terminal the selected row has one color, as today.
4. While typing, the colors follow at once. A text that does not parse has colors too, up to its end: an open quote
   colors what follows as a value, until it is closed.
5. In a line longer than 10,000 letters what comes after them has no color. In the tree the web page shows only the
   first 1,000 letters of a row, as today.
6. Copy, save, undo and search do not change.

## How

- `tagy-core` finds the kinds, for both hosts (ADR 0001). A row of the tree has them from its **Node**: `row_parts` in
  `tree/search.rs` knows each part already.
- The **Raw pane** gets a new module, `crates/tagy-core/src/colors.rs`: a pass over the lines that keeps, for each
  line, what is open at its start (a comment, a tag, a quote, a code block). From that the lines in the window are
  colored when a **Snapshot** is made. After a change the pass runs again from the changed line, and stops at the first
  line after it that starts as before.
- `ViewRow` and `RawLine` get a list `colors`, of a range and a kind. `tagy-ffi` counts the ranges as JavaScript does,
  as for `matches`.
- No new dependency. The packages of CodeMirror were tried: 105 KB more, 0.7-0.9 s for 10 MB, nothing for the terminal.

**Tried before this plan,** a prototype with one pass over 10 MB; the real one does more, so task 2 measures again:

| | natively | wasm |
|---|---|---|
| SVG, 285,000 lines | 7.5-9 ms | 10-14 ms, the first time 37 |
| Markdown, 830,000 lines | 6.5-11 ms | 9 ms, the first time 24 |

60 lines from a known start take 2-3 µs natively.

## Tasks

- [x] **1. Colors of the tree, core.** `colors` in `ViewRow`, from `row_parts`; `tagy-ffi`, `types.ts`; a new term in
      the glossary. Verify: tests for each kind of **Node**, wide characters, a **Match** across two kinds.
- [x] **2. Colors of the Raw pane, core.** `colors.rs`; the starts of the lines kept by the **Document buffer**.
      Verify: tests for each row of the table, for `<script>` and `<style>`, a DOCTYPE with declarations inside, a
      text that does not parse; after random changes the kept starts are the same as those of a new pass; times with
      10 MB, also for typing `<!--` in the first line.
- [x] **3. Web page.** The chosen palette in `theme.ts`, the other two deleted there and on the design page; `tree.ts`,
      `raw.ts`. Verify: `deno task test` in Chrome and Firefox; screenshots against the design page; `deno task speed`
      with no action slower than 50 ms that was not before.
- [x] **4. Terminal.** `Palette`, `tree_row` and `raw_line` in `ui.rs`. Verify: `cargo test -p tagy-tui` with
      `NO_COLOR`, the selected row, a cut row, a found text; by hand in `tmux`, on a dark and a light background.
- [ ] **5. Finish.** `README.md`, `ARCHITECTURE.md`, `ui-guide.md`; close O76. Commit, push, and check the public page.

Each task is one commit with its changelog; only the last is followed by a push. Before each commit: `cargo test`,
clippy without a warning.

## Results

Task 2, as wasm with 10 MB and all lines read before, from the change to the lines in the window: a letter in the first
line 1 ms; `<!--` there 7 ms in XML, a new code block in Markdown 16 ms. To undo those 23 and 26 ms, of which 5 are not
from the colors.

Task 3: with that alone, three actions in Firefox took 54-61 ms that were not over 50 ms before: **Apply**, and with HTML
also showing the text. So the lines are now read only down to the window, and kept after an Apply: 31, 43 and 29 ms.
`deno task speed` misses only what it missed before.

Task 4: the times are those of the version before, all under 50 ms. Seen in `tmux`, with and without `NO_COLOR`, and
its output drawn on a dark and on a light background.

## Risks

- **Markdown is only near to what the parser says.** The colors come from single lines, not from the parser, which is
  too slow for each key. Known differences: a code block by indentation, a heading underlined with `===`, and emphasis or
  code over more than one line have no color of their own. The tree is not affected.
- **Speed.** Typing `<!--` in the first line changes the start of every line, so the whole text is passed again. If
  task 2 finds more than 25 ms for that with 10 MB as wasm, the work stops and is reported.
- **Colors of the terminal.** Its theme decides them; a dark blue on black can be hard to read. The words stay the
  same, and `NO_COLOR` helps.
