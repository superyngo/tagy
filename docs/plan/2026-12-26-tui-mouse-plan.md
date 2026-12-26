# tagy-tui: the mouse, and the width of the Detail panel

Status: Done; approved by the owner 2026-12-26, with every recommended choice

**Goal:** a click, the wheel and a drag work in the terminal as on the web page (BACKLOG O37), and the width and
visibility of the **Detail panel** are kept between runs (O38).

**Not in this plan:** menus on a right click; a change in `tagy-core` or on the web page; a new crate.

## Measured

Release build of a copy, `TestBackend` (no real terminal output), 10 MB of small books, median of 11:

| Work | 80x24 | 250x70 |
|---|---|---|
| redraw only | 45 µs | 228 µs |
| click a row (select + refresh) | 49 µs | 240 µs |
| click `▸▾` of the root | 11.6 ms (worst 24) | 11.4 ms (worst 22) |
| wheel: `top` + `take_snapshot` + draw, also a far jump | 45 µs | 238 µs |
| divider one column (refresh) | - | 240 µs |

With one selected Node of about 10 MB of content:

| Work | huge Attribute value | huge comment with many lines |
|---|---|---|
| redraw only | 1.8 ms | 1.4 ms |
| `refresh()` (any key or click today) | 82 ms | 106 ms |
| divider one column | 81 ms (worst 107) | 140 ms (worst 525) |
| wheel in the Detail panel | 1.5 ms | 1.6 ms |

So only a divider step (and, as today, any action that calls `refresh`) is over 50 ms, and only when a Node of megabytes is selected.
The cause is that `refresh` wraps the whole Detail content again. It exists today for arrow keys too.

tmux 3.8a: when the program in a pane asks for the mouse (1000, 1002, 1006), tmux passes press, release and wheel to it, with `set -g mouse on` and also `off`.

## Terminal text selection, and capture

With the mouse captured, a plain drag no longer selects text in the terminal.

| Terminal | Way to select | Source |
|---|---|---|
| iTerm2 | hold Option and drag | iterm2.com/documentation-general-usage.html |
| Terminal.app | hold Fn and drag (not Option); or View > Allow Mouse Reporting off | Apple guide for the menu; Fn from a third party (tirioncode.com/reference/terminal/mouse) |
| Ghostty | hold Shift and drag (`mouse-shift-capture` default `false`); config `mouse-reporting=false` turns it off | ghostty.org/docs/config/reference |
| tmux | tmux's own drag-copy goes away (events go to tagy); hold the outer terminal's key; it selects across tmux panes | binding `MouseDrag1Pane` |

Also lost: middle/right-click paste in the terminal (paste by keyboard still works, bracketed).
Shift+click may never reach tagy (Ghostty by default, likely others): `Shift+↑↓` stays the sure way to select several.
`c`/`X` copy through OSC 52; Terminal.app likely ignores it, so there Fn-drag or `M` matters.

### Turning modes on and off

- crossterm 0.29 `EnableMouseCapture` asks for 1000, 1002, **1003** (every move), 1015, 1006.
  Do not use it on Unix: write `ESC[?1000h ESC[?1002h ESC[?1006h` (off: `l`, reverse order). No hover is needed.
  Then no move events come, and they cannot hold back the check of the document (`poll(REST)` in `run` restarts on every event).
  On Windows use crossterm's `EnableMouseCapture`/`DisableMouseCapture` (it works through WinAPI, not escape codes); ignore `Moved` there.
- **Exit:** `ratatui::restore` does not turn the mouse off (`ratatui-0.30.2/src/init.rs` `try_restore`). Send disable before it, next to `DisableBracketedPaste` (`main.rs:112`).
- **Panic:** add the same disable to the hook in `main.rs:102-106`.
- **Suspend:** raw mode makes `Ctrl+Z` a key, not a signal, so tagy cannot be suspended from its keyboard.
  `kill -TSTP`, `SIGTERM`, `SIGKILL` restore nothing, today also not the alternate screen. With 1002 only, a leftover mode makes noise only on click or wheel; `reset` fixes it. No signal handling is proposed.
- A failing enable or disable is ignored: tagy then just has no mouse.

## Proposed behavior

Rules:
- Left press acts. Every press clears the bottom-row notice. Release and drag do nothing outside a drag.
- The wheel moves the view under the pointer by 3 rows, never the selection, caret or focus.
  The next key first brings the view back to the selection (or caret, or chosen Problem), then acts.
- Under 20x6 ("too small") the mouse is ignored.

| Where | User action | Result |
|---|---|---|
| Tree row | click | select, focus the tree |
| `▸▾` (columns `indent..indent+2`) | click | open/close; selection stays; view stays |
| Tree row that can open | double click (400 ms, same Node) | open/close |
| Tree row | Shift+click (if the terminal sends it) | `SelectTo` |
| Tree | wheel | scroll |
| Tree title with `/text` | click | open the search bar |
| Search bar | click in it / outside it | place the cursor / close the bar, keep the search |
| Title row `▲ 3` | click | open the Problems list (again: close) |
| Breadcrumb label | click | select that ancestor, focus the tree (`…` does nothing) |
| Detail: name column or title | click | focus the panel, choose that line |
| Detail: value, whole Text/comment/Declaration, Trailing comment | click | edit it (as web) |
| Detail: add-Attribute line | click | type a new name |
| Detail | wheel | scroll, also without focus |
| Open field | click in it / wheel over it | place the cursor / scroll it |
| Open field | click elsewhere | unchanged and not new: close; else submit. Refused: the field stays, nothing more. Else then do the click |
| Raw pane | click / drag / Shift+click | place the caret / select text / extend. Drag above or below the pane scrolls one line per event |
| Raw pane | wheel, horizontal wheel | scroll lines, columns; caret stays (no cursor shown when out of view) |
| Problems list | click entry | choose it, focus the list |
| Problems list | wheel | scroll, chosen entry stays |
| Repair screen | wheel | scroll |
| Bottom row (hints, question, Repair answers, `esc close`) | click a label that starts with one key (`a insert`, `w save`, `s save and quit`, `esc close`, `ctrl+s save`) | as that key. `↑↓ move` and the like do nothing |
| Question shown | click or wheel elsewhere | nothing (modal) |
| Keys window | wheel / click elsewhere | scroll / nothing (modal) |
| Divider `│` | drag | change the width, clamped; `Esc` restores; a resize ends the drag |
| Divider | double click | default width |
| Anywhere | right or middle click | nothing |

Keys (tree, Detail panel, Problems list; not while typing, not in the Raw pane):

| Key | Result |
|---|---|
| `[` | divider left: panel 2 columns wider |
| `]` | divider right: panel 2 columns narrower |
| `\` | default width |
| `i` | hide/show, now remembered |
| `M` | mouse off/on for this run; notice says which |

`[`, `]`, `\`, `M` are unused today (checked against `app.rs` handlers and `text.rs` `tree_keys`).
`[ ] \` do nothing when the panel is not beside the tree (hidden, or under 60 columns); hidden: show a notice "i shows the Detail panel".
CLI: `tagy --no-mouse FILE` starts with the mouse off.

### Width and storage

- Default: today's `(width/3).clamp(24, 48)`, used until the user sets a width.
- Set width: at least **20**, at most `window - 31` (the tree keeps 30). At 60 columns: 20..29.
  Clamp at layout time only; a small window never changes the stored number.
  A `[`/`]`/drag step starts from the shown width.
- Stored file, plain `key=value` lines:
  ```
  detail_width=40
  detail_hidden=true
  ```
  (no `detail_width` line = default).
- Place: `$XDG_STATE_HOME/tagy/ui` if set and absolute; else on Windows `%LOCALAPPDATA%\tagy\ui`; else `$HOME/.local/state/tagy/ui` (macOS too; `wens-dev-principles cli.xdg-paths` allows it for a terminal tool). No usable variable: nothing is stored.
- Read once at start, at most 4 KiB. Missing, unreadable, not UTF-8: defaults. A bad line or unknown key is skipped.
- Write on `i`, `[`, `]`, `\`, double click, and at drag release. Not on `Tab` showing the panel. Not at exit.
  `create_dir_all`, then `tempfile` in the same folder + `persist` (rename); no fsync. Every error is ignored (as web).
- Two tagy at once: each keeps its own values; the last change wins; the rename keeps the file whole.
- No new crate (`tempfile` is already used).

## Choices for the owner

1. **Mouse on by default?** Recommend yes, with `M` and `--no-mouse`. Cost: a plain drag no longer selects terminal text (above). Other: off by default, `M` turns it on.
2. **Should "mouse off" be remembered?** Recommend no (an alias with `--no-mouse` is enough). Other: store `mouse=false`; then `M` writes it too.
3. **Click on a value in the Detail panel edits at once?** Recommend yes, as web. Other: first click chooses, second click edits.
4. **Click elsewhere while typing saves?** Recommend yes, as web; `Esc` still cancels. Other: the click is ignored until `Enter`/`Esc`.
5. **Clickable bottom row?** Recommend yes: it is the terminal's form of the web buttons (save, undo, keys). A click on `d delete` deletes; `z` undoes. Other: only question and Repair answers.
6. **Right-click menus?** Recommend not now: tagy-tui has no menu component. It would be a new backlog item (M-L). Every action has a key and most have a bottom-row label.
7. **Divider dragged very narrow:** recommend it stops at 20; `i` hides. Other: hide as web does (then a stub column is needed to drag it back).
8. **Over 50 ms:** a divider step with a selected Node of about 10 MB content takes 80-140 ms (worst 525 ms once). Recommend accept: the same wait happens today on every key there; drag steps are merged so lag does not pile up. Other: a separate item to wrap only the visible part of the Detail content (changes `ui::detail_view` and `DetailView`; M).

Not proposed: double click to select a word in the Raw pane or field (web has it; small later item); a `Fix` mark on each Problem (use the `m fix` label).

## Implementation tasks, in order

Each task ends with `cargo test -p tagy-tui`, clippy `-D warnings`, fmt. Mouse tests find their cell from the hit map of a `TestBackend` draw, never from fixed numbers.

1. **Store and width.** New `src/state.rs` (path from an env getter, parse, write). `App` gets `store: Option<PathBuf>` (`None` in unit tests) and `detail_width: Option<u16>`. `ui::areas` takes the width. `main.rs` loads it. Keys `[ ] \`, save on `i`.
   Check: tests of parse (missing, garbage, huge, unwritable folder), path per variable, clamp at 60/80/200, `Tab` does not save. `tests/cli.rs` sets `XDG_STATE_HOME` to a temp folder.
2. **View apart from selection.** `App::scrolled: bool`. While set, `refresh`, `take_problems` and `keep_caret_visible` do not scroll to the selection. `on_key` and `on_paste` clear it and `refresh` **before** handling the key (else `fold()` is `None` for a row outside the held Snapshot).
   `ui::draw_raw`: `pane.caret_line - app.raw.top` and `column - app.raw.left` **underflow** when the caret is out of view: set no cursor then, and take the title's line:column from `session.raw_line`.
   Check: scroll far in tree, list, Raw; press a key; no panic, view returns.
3. **Capture.** `main.rs`: enable/disable functions (above), panic hook, `--no-mouse`, `M` (a flag in `App` that `run` applies). `Event::Mouse(m) => app.on_mouse(m, Instant::now())`. After a button press, leave the drain loop so the next event meets a new frame. No check while a drag is on.
   Check: unit test of the flag; pty run (task 7).
4. **Hit map.** `ui::draw` fills `app.hits: Vec<(Rect, Hit)>`, last one wins. Targets carry identity: `Row(NodeId)`, `Mark(NodeId)`, `Crumb(NodeId)`, `Tree`, `TreeTitle`, `Detail`, `Part(usize, Name|Value)`, `Field(rect)`, `Divider`, `Raw(rect)`, `Problem(index)`, `Problems`, `Count`, `Key(KeyCode, KeyModifiers)`.
   Clicks and wheel for tree, Breadcrumb, Detail panel, Problems list, Repair, Keys window, bottom row (split at two spaces; first word = key). `breadcrumb()` and `tree_row` must return their columns. Put the mouse code in new `src/mouse.rs` (`impl App`).
   The wheel changes `top`/`problems_top`/`repair_top` + takes a Snapshot, or `detail_top`/`keys_top`; it never calls `refresh`.
   Check: one test per row of the table above; Chinese texts and CJK labels; `tiny_windows_do_not_panic` also with clicks.
5. **Field and search bar.** `Field::click(col,row)` with `TextArea::screen_to_data(row + scroll_offset, col)` then `CursorMove::Jump` (u16: clamp, do not wrap); `Field::scroll`. Click elsewhere as above: find the target first, then submit, then act.
   Check: saved, unchanged, refused, new Attribute name, insert, wrap.
6. **Raw pane and divider.** Caret = `line.start + raw::offset_of(text, raw.left + x - area.x - MARGIN)`; drag sets `raw.anchor`; clears the remembered column. Divider: `Option<Drag{original}>`, width = `window - x - 1`, only the last drag position of a batch is applied, store on release, `Esc` restores, resize ends; draw `┃` while dragging.
   Check: wide characters and tabs; drag past edges; restore.
7. **Docs and real check.** `text.rs` (`tree_keys` rows and new notices, both languages), README, ARCHITECTURE, BACKLOG O37/O38, CHANGELOG, speed test with click, wheel and divider on 10 MB.
   Check: in a pty, drive the built binary with SGR sequences; assert the output holds the enable codes, and the disable codes after `q`. Panic: check the hook order by a temporary local panic, not committed. By hand: iTerm2, Terminal.app, Ghostty, tmux (selection key, Shift+click, wheel, drag).

One commit for tasks 1 (O38) and one for 2-7 (O37), each with its changelog entry and documents.

## Not verified yet

The keys that select text, and Shift+click, come from documents, not from a trial in a real terminal. Windows and Linux
terminals were not run. The times have no output to a real terminal in them. Exit and panic with the mouse on were only read.

## Outcome, 2026-12-26

On 10 MB, median of 11, without a real terminal: a click on a row 51 µs, `▸` of the root 11 ms (worst 23), the wheel 46-179 µs,
a step of the divider 177 µs. In a pty and in tmux the built binary turns the mouse on once, and off after `q` and after a panic.

Differs from the plan:

- A click on the **Detail panel** leaves a tree that the wheel has moved where it is; so does a click in the **Raw pane**.
- `n N` on the bottom row does nothing: it names two keys. A click outside an empty search bar ends the search.
- A resize while the divider is dragged keeps the width.

Known: after the wheel has moved the selected row out of view, the hints for opening and closing it are missing until the
next key. The line that adds an **Attribute** shows only while the panel has the focus, as before.
