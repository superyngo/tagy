# tagy-core M36: Move sets its IDs itself, and drag a Node into another parent

Status: Done; approved by the owner 2026-12-26, with choice A in C1 to C5, and the design page the same day

**Goal:** `Move` no longer guesses which **Node** is which (BACKLOG O50), and on the web page a **Node** can be dragged into
another parent and looks hand-written there (O66).

**Not in this plan:** a drag in the terminal; a drag from one file to another.

The trials were made in a copy of the repo that is not kept.

## O50: `Move` sets all IDs itself

### Current
`Session::mv` (`session.rs` 2333-2435) builds the new text, calls `edit::apply_structural`, which calls `edit::splice`
(`edit.rs` 1264). `splice` guesses by content which of these shapes it sees. Then `mv` overwrites the IDs of both
groups with `edit::carry_moved_ids` and of the white space between them by place (2405-2432).

| Function (`edit.rs`) | Caller | Guards | After O50 |
|---|---|---|---|
| `move_shape` (1346) | `splice` only | plain swap, ends change place | goes |
| `move_trailing_blank_shape` (1422) | `splice` | `hi` takes its Trailing blank lines | goes |
| `move_leading_comments_shape` (1595) | `splice` | one or both sides have leading comments | goes |
| `move_trailing_comments_shape` (1796) | `splice` | one or both sides have a Trailing comment | goes |
| `trailing_group_len` (1555) | two shapes above | | goes |
| `has_own_trailing_comment` (1775) | trailing comments shape | | goes |
| `leading_group_len` (1538) | shapes, `session.rs` `first_inserted` (3042) | | stays |
| `removal_shape` (1981) | `splice` | delete joins two texts | stays |
| `carry_moved_ids` (2289) | `mv`, `place_moved` | | unused after O50 + O66 |

No other Intent needs a `move_*` shape.

### Prototype: it works
`edit::apply_swapped` (55 lines): parse the run, then give IDs by place: before, `hi` group, white space between, `lo`
group, rest of the blank lines, after. `carry_ids` checks content for every Node; a mismatch is the same refusal as now.

- Differential run (old and new side by side in `mv`, all tagy-core tests): no refusal differs. No ID of a Node with a
  row differs. 103 runs differ only in hidden white space: old gave a new ID, new keeps the old one.
- Without the shapes: all `tagy-core` tests pass, `clippy -D warnings` is clean. Also `a_long_random_sequence…` with 400
  seeds and `siblings` with `--include-ignored` (5 siblings).
- Lines: `edit.rs` 2372 → 1753 (-619), `session.rs` 3179 → 3165 (-14). Net **-633**.

Behavior for the user: none changes. No owner choice. `tagy-tui`: nothing.

## O66: repair `MoveTo`

### Current
`move_to` (2466) takes out: leading comments, Node, Trailing comment, blank lines, but **not** its line
(no `removable`/`whole_lines`, unlike `delete_node`). `place_moved` (2584) puts the raw text at `span.start`,
`span.end` or before the end tag (`insert_position`), not through `placed_insert` as paste does. So no line, no
indentation, and it can land between a Node and its comments.

### Reproduced through real Session calls
`before` → `now` (drag) → `proposed` (prototype). Unless noted, proposed = what cut + paste gives today.

| # | Case (move, position, target) | before | now | proposed |
|---|---|---|---|---|
|1| `m` Inside `r`, no re-indent | `<r>\n  <a>\n    <m k="1">\n      <x/>\n    </m>\n    <b/>\n  </a>\n  <c>\n    <d/>\n  </c>\n</r>\n` | `<r>\n  <a>\n    \n    <b/>\n  </a>\n  <c>\n    <d/>\n  </c>\n<m k="1">\n      <x/>\n    </m></r>\n` | `…<a>\n    <b/>\n  </a>…  </c>\n  <m k="1">\n    <x/>\n  </m>\n</r>\n` |
|2| line of spaces, glued: `m` After `b` | `<r>\n  <a>\n    <m/>\n  </a>\n  <b/>\n</r>\n` | `<r>\n  <a>\n    \n  </a>\n  <b/><m/>\n</r>\n` | `<r>\n  <a>\n  </a>\n  <b/>\n  <m/>\n</r>\n` |
|3| leading comment becomes a Trailing comment: `m` After `a` | `<r>\n  <a/>\n  <b/>\n  <!-- about m -->\n  <m/>\n</r>\n` | `<r>\n  <a/><!-- about m -->\n  <m/>\n  <b/>\n  \n</r>\n` | `<r>\n  <a/>\n  <!-- about m -->\n  <m/>\n  <b/>\n</r>\n` |
|4| **new**: target loses its Trailing comment to the moved Node: `m` After `a` | `<r>\n  <a/> <!-- ta -->\n  <b/>\n  <m/>\n</r>\n` | `<r>\n  <a/><m/> <!-- ta -->\n  <b/>\n  \n</r>\n` | `<r>\n  <a/> <!-- ta -->\n  <m/>\n  <b/>\n</r>\n` |
|5| **new**: target loses its leading comment: `m` Before `a` | `<r>\n  <!-- ca -->\n  <a/>\n  <m/>\n</r>\n` | `<r>\n  <!-- ca -->\n  <m/><a/>\n  \n</r>\n` | `<r>\n  <m/>\n  <!-- ca -->\n  <a/>\n</r>\n` |
|6| **new**: dragged comment row stops being a row, selection jumps: comment After `b` | `<r>\n  <!-- c -->\n  <a>\n    <b/>\n  </a>\n</r>\n` | `<r>\n  \n  <a>\n    <b/><!-- c -->\n  </a>\n</r>\n` | `<r>\n  <a>\n    <b/>\n    <!-- c -->\n  </a>\n</r>\n` |
|7| empty parent: `m` Inside `e` | `<r>\n  <m/>\n  <e></e>\n</r>\n` | `<r>\n  \n  <e><m/></e>\n</r>\n` | `<r>\n  <e>\n    <m/>\n  </e>\n</r>\n` |
|8| empty parent on two lines | `<r>\n  <m/>\n  <e>\n  </e>\n</r>\n` | `<r>\n  \n  <e>\n  <m/></e>\n</r>\n` | `<r>\n  <e>\n    <m/>\n  </e>\n</r>\n` |
|9| self-closing parent | `<r>\n  <m/>\n  <e/>\n</r>\n` | refused "nothing can go inside <e/>" | `<r>\n  <e>\n    <m/>\n  </e>\n</r>\n` (paste does this; **drag not prototyped**) |
|10| **new**: "move" to where it is changes the file: `b` After `m` | (text of #1) | `…</m><b/>\n    \n  </a>…` | unchanged, no undo step |
|11| CRLF: `m` Inside `c` | `<r>\r\n  <a>\r\n    <m>\r\n      <x/>\r\n    </m>\r\n  </a>\r\n  <c>\r\n  </c>\r\n</r>\r\n` | `…<a>\r\n    \r\n  </a>\r\n  <c>\r\n  <m>\r\n      <x/>\r\n    </m></c>…` | `…<a>\r\n  </a>\r\n  <c>\r\n    <m>\r\n      <x/>\r\n    </m>\r\n  </c>\r\n</r>\r\n` |
|12| tabs: `m` After `b` | `<r>\n\t<a>\n\t\t<m>\n\t\t\t<x/>\n\t\t</m>\n\t</a>\n\t<b/>\n</r>\n` | `…\t\t\n\t</a>\n\t<b/><m>\n\t\t\t<x/>\n\t\t</m>\n</r>\n` | `…<a>\n\t</a>\n\t<b/>\n\t<m>\n\t\t<x/>\n\t</m>\n</r>\n` |
|13| comment at first line of file: Before `a` | `<!--c-->\n<r>\n  <a/>\n</r>\n` | `\n<r>\n  <!--c--><a/>\n</r>\n` | `<r>\n  <!--c-->\n  <a/>\n</r>\n` |
|14| to root level: comment Before `r` | `<r>\n  <!--c-->\n  <a/>\n</r>\n` | `<!--c--><r>\n  \n  <a/>\n</r>\n` | `<!--c-->\n<r>\n  <a/>\n</r>\n` |
|15| blank lines, `m` After `a` | `<r>\n  <m/>\n\n  <a/>\n  <b/>\n</r>\n` | `<r>\n  \n  <a/><m/>\n  <b/>\n</r>\n` (blank lines lost) | `<r>\n  <a/>\n  <m/>\n\n  <b/>\n</r>\n` (paste loses them; choice C1) |
|16| HTML: `p` After `h1` | `<body>\n  <div>\n    <p>m</p>\n  </div>\n  <section>\n    <h1>t</h1>\n  </section>\n</body>\n` | `…<div>\n    \n  </div>…<h1>t</h1><p>m</p>\n…` | `…<div>\n  </div>…<h1>t</h1>\n    <p>m</p>\n…` |
|17| HTML `pre`: After `p` | `<body>\n  <div>\n    <pre>\n a\n  b</pre>\n  </div>\n  <p>x</p>\n</body>\n` | `…<p>x</p><pre>\n a\n  b</pre>…` | `…<p>x</p>\n  <pre>\n a\n  b</pre>…` (content untouched) |

### Cases that are already right, or the same before and after
- Into own descendant, onto itself, root Element, void HTML Element (`<br>`), text next to text: refused. Keep.
- `xml:space="preserve"`: no spaces added inside it (source and target). Mixed content: moved inline, no added spaces.
  A Node taken out of mixed content gets its own line at a block target. Same as paste.
- Namespace prefix: moved as written. Not checked: whether `n:` is still declared at the target (paste does not either).
- Undo gave back the exact text in every case that changed it.
- Several selected rows: now refused when the dragged ID is the selected one (`perform`, `OneNodeOnly`); paste takes all.
- Filter on: `Move` refuses (`EndFilterFirst`), `MoveTo` does not.

### Markdown
`move_markdown_to` has its own path. Same text as paste for: block into quote, block into item, item reorder, heading,
quote into item, into an empty quote. Refused ("would change another Node") where paste succeeds:
- `- a\n- b\n- c\n`, item `c` Inside item `b` (nesting an item: any item into any item). Paste: `- a\n- b\n  - c\n`.
- item out of a list to Before a heading. Paste: `…- x\n\n## B…`.
- inline `**b**` After a paragraph (refusal is reasonable: inline cannot stand between blocks).
Nesting items by drag is an obvious gesture, so it should work (task 5). **Not prototyped.**

### HTML without end tags
- `li` with end tags, or omitted ones moved down: works.
- `<ul>\n  <li>one\n  <li>two\n  <li>six\n</ul>\n`, `six` Before `one`: prototype refuses "would join two texts"; paste
  gives `…<li>six\n  <li>one\n  <li>two\n  </ul>\n`. Cause: the `li` span includes its trailing line break, and the
  prototype trims the markup. Fix in task 2: trim the moved text's trailing white space, and accept a Node that ends later.
- `li` into another list with omitted tags: both drag and paste refuse.

### Can `MoveTo` reuse cut + paste and keep IDs? Yes
The trial:
1. Take out exactly as `delete_node`: `extent()` + `removable()`; keep `extent.text` as the moved text.
2. Put in through `placed_insert` (line, indentation, never between a Node and its Extent).
3. New `edit::apply_placed`: the moved Nodes keep their IDs through `carry_over` (it ignores changed white space, so
   re-indented subtrees keep all IDs); the moved text must start and end at Node borders, else `JoinsTexts`.

Results: `siblings` (every list up to 5), 200-seed editing sequence, `markdown`/`html` with `SEEDS=3000`, `search`: pass.
9 tests fail only because they expect the old text: 2 in `editing.rs` (`a_node_leaves_the_trailing_comment…`,
`a_trailing_comment_after_a_space…`), 7 `move_to_*` in `intents.rs` (blank-line rule). Their new expectations follow
the table and C1. Not in the prototype: self-closing target, HTML trim, Markdown, clippy clean-up.

Several rows: with `extent(targets(moved))` three selected Nodes (with comments) move together into an empty parent,
one undo step. To do: keep them selected afterwards (set `anchor`); refuse when the target is inside any of them; root
check on the range.

### Speed, 10 MB XML (367,381 rows), median of 9, load average about 2.8
Core in wasm under Deno, one dispatch and two Snapshots. **No browser drawing** (there is no drag UI to drive).

| Action | now ms | prototype ms |
|---|---|---|
| Move down (`J`), for comparison | 14.9 | 14.5 |
| `MoveTo` two siblings on | 29.7 | 31.7-34.4 |
| `MoveTo` first → last | 35.1 | 42.9 (worst 43.9) |
| `MoveTo` last → inside first | 20.5 | 20.0 |

Native release, one Snapshot: now 36 / 42 / 29, prototype 38 / 47 / 28; Undo 28.
Risk: "far" is 43 ms before drawing; with drawing in Firefox it may pass 50 ms. A move is two edits, each like one
`J`. Task 9 measures it in `speed.ts`; if above 50 ms, bring the number to the owner. Removing the old 10 MB
`text.clone()` in `move_to` saved about 2 ms on the near case, nothing on the far one. The reason for the 8 ms growth on
the far case is not profiled.

## The drag (design)

Facts: `tree.ts` draws only rows near the window (20 px each) and replaces all of them on each draw, so pointer
capture must be on `tree.element`; above 15,000,000 px the scroll is scaled; a long press on Android opens the node menu
(`contextmenu`); HTML5 file drop only reacts to type `Files`; `ViewRow` has `depth`; `T`, `K`, `J`, `X`, `c`, `v` are taken,
`m` is free in the tree (used only in the Problems list).

### Actions and results
| User action | Result |
|---|---|
| Press a row with mouse or pen, move 5 px | Drag starts. That Node is selected, or, if it is one of several selected, all go. A chip at the pointer shows the label, or "3 Nodes". Under 5 px it is a click, as now |
| Press on `▸`, `⋮`, or with shift / right button | Never a drag |
| Over the top quarter of an Element row | Line above the row, indented to its depth: **before** |
| Over the middle half of an Element row | Row has an accent frame: **inside**, as last child |
| Over the bottom quarter | Line below: **after**. On an open Element with children: line at child depth: **first child** (`Before` the first child) |
| Over a Text, Comment or Declaration row | Top half before, bottom half after |
| Bottom quarter of the last row of a subtree | Pointer x chooses the level (the line's indentation shows it): after the row, or after one of the parents that end there |
| Below the last row | After the last top-level Node; in XML, inside the root as last child |
| Rest 600 ms over the middle of a closed Element | It opens. Opened by the drag and not holding the drop: closed again at the end |
| Pointer within 32 px of the top or bottom edge | Scrolls, faster nearer the edge (4 to 30 rows/s); goes on while the pointer rests. Scroll by rows (`tree` sets its own `top`), so the scaled scroll of huge files does not jump |
| Wheel during a drag | Scrolls; the target is computed again |
| Over itself, its descendants, or a place where nothing would change | No line, cursor `not-allowed`; a release does nothing, no message |
| Over a place the core refuses cheaply (inside a leaf, `<br>`, beside the root) | No line, `not-allowed`; the bottom row says the reason while over it |
| Release | `MoveTo`; the moved Nodes are selected and in view |
| Release, and the core refuses (joins texts, HTML, Markdown) | Nothing changes. Bottom row: `✖` and the core's reason, as every refusal |
| Escape, `pointercancel`, window loses focus, right button | Drag ends, nothing changes, opened rows close |
| Filter on | No drag. On the first 5 px: "end the filter first…" (same Reason as `K`/`J`) |
| A field is open | `settle()` first; if refused, no drag |
| Touch (finger) | No drag: a swipe scrolls, a long press opens the menu, as now (choice C2) |
| Keyboard | Cut `X` then paste `v`, as today (choice C3) |

The Lint timer is already stopped on `pointerdown`. A `ResizeObserver` redraw during a drag: compute the target again
after each `draw`. Swallow the `click` that follows a drag. `ui.reorder-index`: the host sends IDs, never indexes; tests
must still move down as well as up.

The host does not decide what is allowed. Add to the core a read-only query, also in `tagy-ffi` and `types.ts`:
`drop_at(moved, row, zone: Top|Middle|Bottom, depth) -> {target, position, line_row, line_depth} | Refusal | Nowhere`.
It holds the zone rules above (which need parents that may be outside the window), and only cheap checks; full
refusals come from `dispatch`.

## Choices for the owner

- **C1. Blank lines after a moved Node.** A (recommended): they go with it, except when it becomes the last child
  (no blank line before an end tag). B: drop them, as cut + paste does today. The glossary's Extent says they go with a
  moved Node, so A. (Today: dropped unless nothing follows.)
- **C2. Touch.** A (recommended): no drag on touch; cut and paste stay. B: drag by a grip shown on the selected row
  (a swipe elsewhere still scrolls); more design and tests on a real phone.
- **C3. Keyboard and phone "Move to…".** A (recommended for this batch): cut and paste only. Limit: they cannot put a
  Node into an empty Element that is not the root. B: `m` and a menu entry "Move to…": arrows or a tap choose a row,
  `b`/`i`/`a` before/inside/after, Enter moves, Escape ends. Reuses the line and `drop_at`, and also serves touch.
- **C4. Several rows.** A (recommended): dragging one of them moves all, as delete and cut do. B: one Node only.
- **C5. Markdown item nesting by drag.** A (recommended): repair it in this batch. B: ship with the refusal; way is paste.

## Tasks, in order
1. **O50.** `edit.rs`: add `apply_swapped`, delete the six functions and their `splice` calls; `session.rs` `mv` calls
   it, and its doc comment; `ARCHITECTURE.md` `splice` paragraph.
   Check: `cargo test -p tagy-core`, `-- --include-ignored` for `siblings`, clippy.
   Done 2026-12-26: as planned; `edit.rs` is about 620 lines shorter.
2. **`MoveTo` XML/HTML.** The trial, cleaned: no-op check without the dummy `"<x/>"` call, no `text_before` clone and
   the now dead "moved to where it was" block, delete `carry_moved_ids`, HTML trailing white space. Update the 9 tests.
   Check: table rows 1-8, 10-17 as tests in `intents.rs`, plus the HTML `six` case.
   Done 2026-12-26, with `tests/move_to.rs`. Two differences. The moved text is not trimmed in `move_to`:
   `placed_insert` trims it where it gives a line of its own, and `apply_placed` lets an element without an end tag run
   on; trimming it glued `li` to `li`. After `six` is moved up, the line of `</ul>` keeps two spaces, as after a delete
   or cut. Blank lines are also left out beside text (mixed content) and under `xml:space="preserve"`.
3. **Self-closing target.** Use `fill`'s `Kept::Filled` path, then `carry_over(old, filled.children)`. Check: row 9.
   Done 2026-12-26: as planned; `fill` shares its edit with `MoveTo`.
4. **Several rows and Filter.** `perform`: remove `MoveTo` from `OneNodeOnly`; `move_to` uses `targets`, keeps the
   selection; `EndFilterFirst` for `MoveTo`. Check: new tests; `siblings.rs` with a selection of two.
   Done 2026-12-26: as planned, also in Markdown (`move_markdown_to` takes the selected Nodes).
5. **Markdown nesting** (C5). `markdown_nodes.rs` `move_markdown_to`. Approach open: find why `restructured` with an
   insert and a removal draft refuses where delete then insert succeeds; if needed, two Parts as XML does, carrying IDs.
   Check: the two refused cases give paste's text and keep IDs.
   Done 2026-12-26, the first way. The cause: the wanted tree had the item right under its new parent, and Markdown
   puts a list around it. Where there is a list beside the place, the item goes into that one; else the wanted tree has
   a new list. Ordered items that go under another item are numbered from 1, as another number is no list there. Inline
   content moved between blocks is still refused.
6. **Design page.** `design/system/pages/15-drag.tsx` (states: before, inside, after, level choice, several, refused,
   edge scroll, phone if C2/C3 B); fix the stale "Move" text in `07-move-copy-paste.tsx`. `deno task check`, `build`,
   `shot`. **Owner reviews before task 8.**
   Done 2026-12-26: the owner approved the page, with one addition: a comment that goes along has the colour of the
   selection too, but lighter. So the host also needs the rows that go (task 8).
7. **`drop_at`** in core, `tagy-ffi`, `types.ts`. Check: `tests/` cases per zone, `core_test.ts`.
   Done 2026-12-26: `Session::drop_at` in `session/drag.rs`, `dropAt` in JavaScript:
   `dropAt(moved, row, zone, depth): DropPlace | Refusal | null`, with `DropPlace`
   `{ target, position, line_row, line_depth }`. `row` counts the View rows, and `total_rows` is below the tree. The page
   gives an Element row `Top`, `Middle` or `Bottom` by quarters, and any other row `Top` or `Bottom` by halves (`Middle`
   there is refused). `depth` counts only for `Bottom`. For `Inside`, `line_row` is the row to frame, also the root's when
   the pointer is below an XML tree; else the line is above the row `line_row`. A level where the Nodes cannot stand is
   passed over for the nearest one that can; the reason comes only when there is none.
   With it, `MoveTo` looks up the target once instead of three times: on 10 MB, core in wasm with two Snapshots, a move
   from the first to the last place took 50-55 ms before that and 28 ms after. `dropAt` takes at most 8 ms.
8. **Web drag.** New `web/src/drag.ts` (pointer, threshold, edge scroll, hover open), `tree.ts` (draw line/frame,
   `scrollRows`, redraw hook), `app.ts` (wiring, click swallow, Escape before `onKey`), `strings.ts` (chip, help line
   "drag: move a Node" in both languages). `worker.ts` and `keys.ts` need no change unless C3 B.
   Check: `browser_test.ts` with `page.mouse` in Chrome and Firefox (down and up, inside, Escape, refusal, filter,
   edge scroll, phone swipe still scrolls).
   Done 2026-12-26: as planned, with these differences. `Session::dragged` is new: the rows that go, for the lighter color
   of a comment. Out of the tree there is no place, so a release there changes nothing; above and below it the tree goes
   on scrolling. Every other key is off during a drag. A pen was not tried: a browser may scroll with it instead.
9. **Speed and docs.** `speed.ts`: time a far drop (release → drawn) and pointer moves. `CHANGELOG.md`,
   `ARCHITECTURE.md`, `BACKLOG.md` (close O50, O66), `ui-guide.md` decisions.
   Done 2026-12-26. Median and worst ms with drawing, Chrome / Firefox: start a drag 11, 12 / 12, 13; over another row
   8, 8 / 10, 10; drop from last to first 23, 24 / 23, 24; from first to last 31, 31 / 32, 33; undo 22, 24 / 23, 25.

`tagy-tui`: sends no `MoveTo`, so no change. If it later gets "Move to", it gets several rows, the filter refusal and
`drop_at` for free. New `Reason`s must have both languages; none is needed by this plan.

One commit for each task, each with its changelog entry; documents go with the task they describe.

## Risks and not verified
- Speed with browser drawing not measured; far move may exceed 50 ms (43 ms core).
- The drag design is not built or tried; thresholds and times are starting values. No phone or pen tried.
- Self-closing drag, HTML trim fix, Markdown nesting: not prototyped.
- `apply_placed` compares white space loosely around the insert point; the random and sibling tests pass, but a test
  that untouched bytes outside the two places stay equal should be added in task 2.
- A multi-line comment or text keeps its inner indentation when moved (as paste does).
- HTML: into an `li` without end tag, the next `li` lands on the same line (`<em>m</em><li>two`), as with paste.
- Web tests and `deno task speed` were not run; no web code changed.
