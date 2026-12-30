# UI guide

What to follow when building a tagy host, and which skill file to load when. Load a file only when
its trigger comes up. The table was built from each skill's index, not from reading every file.

## Baseline rules

| Rule | Source |
|---|---|
| Hosts own rendering, input plumbing and platform I/O only; no rule the core owns is redone in a host | `rust-crossplatform-app`, doctrine |
| A host redraws from the **Snapshot** and keeps no copy of the document state | `rust-crossplatform-app`, pattern 1 |
| One web bundle, embedded unchanged by Tauri; host differences sit behind runtime flags | `rust-crossplatform-app`, pattern 2 |
| One platform at a time: usable before the next starts; each host has a manual acceptance list, run on the real artifact | `rust-crossplatform-app`, ground rules |
| A TUI component is State (plain data), Geometry (pure, `None` if too small), Render (no mutation, emits a hit map) and Input (resolves against the hit map on screen) | `tui-components`, doctrine |
| Breaking a MUST principle needs an ADR; breaking a SHOULD needs a one-line reason in the commit body | `wens-dev-principles`, grades |
| Pixel UI: the owner reviews the design page before app code; tokens, not literals | `ui-design`, hard rules |

## Decisions

- Host order: `tagy-tui` first, then `tagy-ffi` with `web/`, then `tagy-tauri` (owner, 2026-12-23);
  `tagy-tauri` waits until the features are complete (owner, 2026-12-24).
  The first two are built.
- An action takes less than 50 ms with a 10 MB file, drawing included; measure the web page with
  `deno task speed`. What is slow there is mostly the number of **Snapshots** and of copies of the
  whole text for one action.
- The TUI uses the approved O5 layout: **Document tree** as the main area, **Detail panel** as a
  sidebar, **Problems list** at the bottom (owner, 2026-12-23).
- The approved pages are `design/system/pages/00`-`08`, drawn for web width. `ui-design` covers
  pixel UI only, so TUI sketches go in the TUI plan as text. The owner
  approved `09` and `10` (the web page) on 2026-12-24, chose the app icon (`11`, `AppIcon`), and put
  the buttons that open and close the whole tree in its title row, also on a phone, that day.
  Also that day: several selected **Nodes**, Cut, and signs (`↵`, `→`, `·`) for a text of only white space,
  in every host.
- **Format** of the whole document is a word in that title row, not an icon and not only in the menu; for the
  selected **Nodes** it is in their menu (`12`, `10`; owner, 2026-12-25).
- The number of **Problems** is at the end of the web page's bottom row; on a phone the open **Problems list** takes
  the place of the **Detail panel** (`13`; owner, 2026-12-25). It has the sign of the most severe one. When the list cuts
  the message of the chosen entry, the bottom row has all of it, on more lines if needed (`13`, B; owner, 2026-12-25).
- On the web page a **Node** is dragged with a mouse or pen (`15`; owner, 2026-12-26): a line or a frame shows where it
  goes, and a comment that goes along has the color of the selection, but lighter. A finger scrolls and opens the menu;
  on a phone and by keyboard the way is Cut and paste. Dragging one of several selected **Nodes** takes them all.
- The name of an **Attribute** is edited where it stands, in a box of half the panel, with the value beside it; a new one
  is typed there too (`10`; owner, 2026-12-30). In Markdown the names are fixed: a click only chooses the line.
- Tags, names, values and marks have **Syntax colors**, in the tree and in the **Raw pane** (`16`, the calm one of three
  palettes; owner, 2026-12-30): blue tags, grey names, green values, away from the red and yellow of **Problems**.
  Comments are brighter than before, in italics. A found text, the selection and the signs stay above them. There is no
  switch; the terminal uses its own blue and green, and none with `NO_COLOR`.
- The web page is public at `https://tagy.turkeyang.net/`, from each push to `main` (owner, 2026-12-24). An open
  page is never replaced by a newer build; that comes at the next opening.

## Load on demand

Paths are relative to `skill://<skill>/references/`.

| When | Skill | Read |
|---|---|---|
| Before the first host crate | `rust-crossplatform-app` | `architecture.md`, `tech-stack.md` |
| Per-host gotchas (TUI, wasm, Tauri, Android) | `rust-crossplatform-app` | that host's part of `platform-practices.md` |
| Shipping | `rust-crossplatform-app` | `packaging-release.md` |
| Before the first UI code of any host | `wens-dev-principles` | `ui/principles.md` |
| Before the first TUI component (once) | `tui-components` | `contracts.md` |
| Choosing a crate or self-writing | `tui-components` | `ecosystem.md`, `catalog.md` |
| **Document tree** | `tui-components` | `components/toggle-tree.md` |
| Tree scrolling | `wens-dev-principles` | `ui/scrollable-list-viewport.md` |
| Sidebar split, **Problems list** drawer | `tui-components` | `components/split-panes.md` |
| **Attribute** table | `tui-components` | `components/table.md` |
| **Breadcrumb**, key hints | `tui-components` | `components/breadcrumb.md`, `components/key-hint-bar.md` |
| Refusal notices, confirms | `tui-components` | `components/toast.md`, `components/modal-dialog.md` |
| Command menu or palette | `tui-components` | `components/menu-dropdown.md`, `components/command-palette.md` |
| Any text field, **Raw pane** | `wens-dev-principles` | `ui/text-editing-contract.md` |
| Selecting several **Nodes** (**Remark**) | `wens-dev-principles` | `ui/list-selection-model.md` |
| Move or drag | `wens-dev-principles` | `ui/reorder-index-offsets.md` |
| Web popups and re-render | `wens-dev-principles` | `ui/pointer-ui-gotchas.md` |
| Sharing UI across hosts | `wens-dev-principles` | `ui/single-source-and-cross-platform.md` |
| `tagy-tui` command-line arguments | `wens-dev-principles` | `cli/principles.md` |
| Reviewing a finished host | all four | the Audit and Common Mistakes sections of `SKILL.md`, where present |
| Changing a design page | `ui-design` | `page-layout.md`, `tokens-and-css.md`, `review.md` |
| Design page to web code | `ui-design` | `handoff.md` |

Prior art for the same split: `~/repos/confy/crates/confy-tui`, `confy-ffi`, `confy-tauri`, and
`~/repos/confy/web`.
