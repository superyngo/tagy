# tagy-tui 1: read-only terminal host

Status: Done

**Goal:** `tagy file.xml` opens a file in the terminal and lets the user browse it: move, fold,
read the **Detail panel**, follow the **Breadcrumb**. Nothing changes the file. This is step 2 of
the UI work (BACKLOG O27) and the first host.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` stories 64, 65, 79, 82-84, 89, 90 and
93; approved layout (O5) `design/system/pages/00`, `01`, `04`, `08`; rules and skill files in
[ui-guide.md](../reference/ui-guide.md); prior art `confy-tui`.

**Terminology:** no new glossary entry.

## Screens

`█` is the focused row or title (strong style), `░` the selected row while the focus is elsewhere
(weak style).

80 columns, focus in the tree:

```text
┌────────────────────────────────────────────────────────────────────────────────┐
│ books.xml                                                           tagy 0.0.0 │
│ catalog › book                                                                 │
│ DOCUMENT TREE                                       │ DETAIL PANEL             │
│   <?xml version="1.0" encoding="UTF-8"?>            │ tag    book              │
│   <!-- a basic document -->                         │ id     b1                │
│ ▾ <catalog>                                         │ lang   en                │
│█  ▾ <book id="b1" lang="en">████████████████████████│                          │
│     ▸ <title>                                       │ <!-- first print -->     │
│     ▸ <price currency="USD">                        │                          │
│     ▾ <notes>                                       │                          │
│         CDATA raw <markup> inside                   │                          │
│   ▸ <book id="b2" lang="zh-Hant" title="一本名稱很… │                          │
│                                                     │                          │
│                                                     │                          │
│ ↑↓ move  ←→ fold  space toggle  ⌫ parent  tab detail  i hide detail  q quit    │
└────────────────────────────────────────────────────────────────────────────────┘
```

Focus in the **Detail panel**, long text selected. Text wraps and scrolls; the position is at the
right of the bottom row:

```text
┌────────────────────────────────────────────────────────────────────────────────┐
│ books.xml                                                           tagy 0.0.0 │
│ catalog › … › description › text                                               │
│ DOCUMENT TREE                                       │█DETAIL PANEL█████████████│
│     ▾ <description lang="en">                       │ First paragraph of a long│
│░        First paragraph of a long text that does no…│ text that does not fit on│
│       ▸ <b>                                         │ one row. The whole text  │
│         and then it goes on after the tag.          │ is here, wrapped, with   │
│     ▸ <price currency="USD">                        │     its own line breaks  │
│ ↑↓ scroll  esc tree  q quit                                           1-5/32   │
└────────────────────────────────────────────────────────────────────────────────┘
```

Under 60 columns one region shows at a time, and `Tab` switches:

```text
┌────────────────────────────────────────┐  ┌────────────────────────────────────────┐
│ books.xml                              │  │ books.xml                              │
│ … › book                               │  │ … › book                               │
│ DOCUMENT TREE                          │  │█DETAIL PANEL███████████████████████████│
│ ▾ <catalog>                            │  │ tag    book                            │
│█  ▾ <book id="b1" lang="en">███████████│  │ id     b1                              │
│     ▸ <title>                          │  │ lang   en                              │
│                                        │  │                                        │
│ ↑↓ move  ←→ fold  tab detail  q quit   │  │ ↑↓ scroll  tab tree  q quit            │
└────────────────────────────────────────┘  └────────────────────────────────────────┘
```

- Rows from top to bottom: file name and version, **Breadcrumb**, region titles, content, key
  hints. The hints list only keys that do something now; the least important drop first.
- The **Detail panel** takes a third of the width, 24 to 48 columns.
- Below 20 columns or 6 rows, one line says the window is too small.
- There is no **Problems list** yet: nothing produces **Problems**. It gets the bottom area when
  **Lint** lands.

## Rows

Drawn as on design page `00`:

| Row | Drawn as | Color |
|---|---|---|
| **Element** | `<tag name="value">` with `▾`, `▸` or a blank | normal |
| **Text node** | its text; line breaks and tabs become one space | normal |
| **CDATA** | `CDATA` marker, then its text | marker dim |
| **Comment** | `<!-- text -->` | dim |
| **Declaration** | its source text | muted |

Too-long text ends in `…`, measured in display width, so Chinese text lines up. Indent is two
columns per level, at most half the tree's width. Colors are the terminal's own 16, so light and
dark themes both work. With `NO_COLOR` set, focus is reverse video.

## Keys

| Key | Tree | Detail panel |
|---|---|---|
| `↑` `↓`, `k` `j` | previous, next row | scroll |
| `PgUp` `PgDn`, `Home` `End`, `g` `G` | page, first, last | same |
| `→` `l` | open; if open, go to the first child | |
| `←` `h` | close; if closed or a **Leaf node**, go to the parent | |
| `Space` | open or close | |
| `Backspace` | go to the parent without closing anything | |
| `Tab` | go to the **Detail panel**, showing it if hidden | back to the tree |
| `i` | hide or show the **Detail panel** (60 columns and wider) | same |
| `Esc` | | back to the tree |
| `q`, `Ctrl+C` | quit | quit |

`←` and `→` differ from confy, where they change a value. The letters confy uses for editing
(`e a d c x v r w z y`) stay unbound for step 3.

## Opening a file

- `tagy <FILE>`, `--help`, `--version`. No argument: full help and exit code 2.
- The first row is selected when the file opens, so the cursor is always visible.
- Problems before the screen starts go to stderr, with exit code 1:
  - unreadable file: path and system error; not UTF-8: says so;
  - an extension the core refuses: says only `.xml` opens for now;
  - does not parse: `books.xml:2:6: expected </b>, found </a>` with line and column.
    **Repair** is step 5;
  - output is not a terminal: says so.
- Over 50 MB: `books.xml is 62 MB. Opening it may be slow. Open anyway? [y/N]`, asked in the shell.
  Page `08` draws a dialog over an open document; here none is open yet.
- A UTF-8 byte-order mark is removed before the core sees the text; the core refuses it otherwise
  (checked 2026-12-23). Saving must put it back: recorded on O28.

## Code

| File | Holds |
|---|---|
| `crates/tagy-tui/Cargo.toml` | package `tagy-tui`, binary `tagy`, `publish = false` |
| `src/main.rs` | arguments, opening, the size question, the event loop |
| `src/app.rs` | `App`: the **Session**, its last **Snapshot**, scroll offsets, focus, panel shown; `on_key` |
| `src/ui.rs` | layout from the window size, drawing, text cutting and wrapping, all user-visible strings |

- `App` keeps no copy of document state. Whether a row can open, the parent, and the row number
  all come from the **Snapshot**. The core does not change.
- Moving: work out the target row, scroll only if it leaves the window, take its ID from the held
  **Snapshot** (asking for that one row when it is outside), dispatch `SelectNode`, take one new
  **Snapshot**. All waiting keys are handled before the next draw, so holding `↓` does not lag.
- **Detail panel** lines are wrapped when the selection or width changes, not on each draw.
- `ratatui::try_init` and `restore` handle raw mode, the alternate screen, and panics. If setup
  fails halfway, `restore` runs too.

`Cargo.toml` (root):

```diff
-members = ["crates/tagy-core"]
+members = ["crates/tagy-core", "crates/tagy-tui"]
```

Dependencies: `tagy-core` (path), `ratatui = "0.30"` (its re-exported `crossterm` is used, so there
is no second version to keep in step), `clap = { version = "4", features = ["derive"] }`,
`unicode-width = "0.2"`. confy-tui uses all three outside crates.

## Not in this step

Editing, saving and undo (O28); search (O29); **Raw pane** and **Repair** (O30). Also:

- **Mouse**: turning it on takes over the terminal's own text selection. Every action has a key.
- **Resizing the Detail panel and remembering its state**: needs a state file, which nothing else
  needs yet. `ui.panes-adjustable` is a SHOULD; the commit body gives this reason.
- **Help screen**: the bottom row and `README.md` list the keys. It comes with step 3's many keys.
- **Other languages**: English only, with every string in `ui.rs`.

Mouse, resizing and languages get one BACKLOG row each when this lands.

## Tasks

- [x] **0. Undo the spec edit in M21.** M21 changed two passages of the approved spec, but
      `CONTEXT.md` freezes specs once approved. Restore them. `ARCHITECTURE.md` already states both
      rules. Own commit. → verify: the spec equals its version before `9362a85`.
- [x] **1. Crate and opening.** → verify: tests that run the built `tagy` for no argument, missing
      file, `.txt`, not UTF-8, and a file that does not parse; each checks message and exit code.
      BOM and the size limit are unit tests.
- [x] **2. App: keys and scrolling.** → verify: tests that send key events and read the
      **Snapshot**: every key above; the four edge cases of sticky scrolling (inside, bottom, top,
      bottom back to top); fewer rows than the window; cursor visible after a resize; closing a
      parent; `←` on a root row does nothing.
- [x] **3. Drawing.** → verify: tests on an in-memory screen: each row kind; the three screens
      above; `…` with Chinese text; the **Breadcrumb** folding its middle; hints that match the
      state; `NO_COLOR`; sizes 0×0, 1×1 and 19×5 without a panic.
- [x] **4. The real program.** → verify: run the release build in `tmux` at 80×24 and 50×15 on
      `basic.xml`, on a real SDK file, and on the generated 10 MB file; read the screen back;
      confirm the shell is normal after `q` and that the files are unchanged. Record the time from
      key to drawn frame on 10 MB: target 50 ms.
- [x] **5. Docs and commit.** `README.md` (how to run, keys), `ARCHITECTURE.md`, `development.md`
      (commands for `tagy-tui`), `CHANGELOG.md`, plan index; close O27. Tests, clippy and format
      clean for both crates; `tagy-core` still builds for wasm. One commit for tasks 1-5.

## Result

2026-12-23, release build, macOS arm64, generated 10 MB file, median of 11, key to drawn frame:
`Down` 16 ms, `End` from the top 40-42 ms, `Up` and `PageUp` at the end 24 ms, to a far parent 24 ms,
folding the root 8 ms. `App` holds one page of rows on each side of the window, which halved
`PageUp` (was 49 ms). Run in `tmux` with the fixture, an SDK style sheet and the 10 MB file: files
unchanged, shell normal afterwards.

## Owner's check in a real terminal

After task 5, on a file of your own:

1. `cargo run --release -p tagy-tui -- your-file.xml`
2. Hold `↓` to the bottom, then `↑`: the cursor moves up the screen before the list scrolls.
3. Close a parent with `←`, open it with `→`.
4. `Tab` into a long text and scroll it; `Esc` back.
5. Make the window narrow, then wide.
6. `q`: the shell looks as before.

## Owner decisions (2026-12-23)

The owner accepted every recommendation.

1. **`←` and `→` fold the tree**, unlike confy, where they change a value. Recommended: yes; it is
   the usual tree behavior and XML values are plain text.
2. **No mouse in this step.** Recommended: yes, add it later as its own step if you miss it.
3. **English only for now.** Recommended: yes. The core's messages are English too, so
   translation is better decided once for the core and every host.
4. **Undo the spec edit (task 0).** Recommended: yes. The alternative is to allow dated revisions
   of approved specs and say so in `CONTEXT.md`.
