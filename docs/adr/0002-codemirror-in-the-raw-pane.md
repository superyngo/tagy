---
status: implemented (2026-12-24)
---

# The web Raw pane is CodeMirror, with a second copy of the text

The core holds the text of the **Raw pane** (the **Document buffer**), its undo steps and its errors.
In the browser, the thing that is typed in must hold the text too: input methods, marking with the
mouse and screen readers work on what is in the page. The web **Raw pane** is therefore CodeMirror 6
(`@codemirror/state`, `@codemirror/view`), and while it is shown the text exists twice. That goes
against the rule that everything has one source (`ui.single-source`), so the second copy has limits:

- **The core decides.** Each change goes to it at once, as lines and UTF-16 columns. CodeMirror's own
  undo is not loaded. After undo, redo, Apply, Cancel and a **Repair**, the text and the caret come
  from the core.
- **The copies are compared:** the lines in the window each time they are drawn, the whole text
  before an Apply. When they differ, the core's text is shown and the user is told.
- **One file knows it:** `web/src/raw.ts`. The copy is given up when the tree is shown again.
- **Lines are the core's.** CodeMirror takes a single carriage return for a line end, the core does
  not, so the text is split before CodeMirror gets it. The kind of line end is not in CodeMirror at
  all: a new line gets that of the file.

Alternatives considered and rejected:

- A `<textarea>` with the whole text: 208 ms for a key in Chrome with a 10 MB file, and it turns every
  CRLF into LF, which breaks untouched bytes.
- An own editor on the core's lines, as in `tagy-tui`: one copy, but input methods, marking, touch and
  screen readers would all have to be built again, each hard to get right in a browser.
- `@codemirror/commands` for the keys: more dependencies, and most of it is for undo and for
  languages. The few keys the browser cannot do itself in a text that is only partly in the page are
  in `raw.ts`.

The cost: two dependencies, the memory of the second copy, and the comparing.
