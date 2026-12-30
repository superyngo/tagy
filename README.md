# tagy

A tree editor for tag-based markup: XML, HTML, and Markdown in one tree model.

Sibling of [confy](https://github.com/superyngo/confy) (key–value config formats); tagy
targets element + attribute trees instead. Scope and vocabulary are in [CONTEXT.md](CONTEXT.md);
current architecture in [docs/reference/ARCHITECTURE.md](docs/reference/ARCHITECTURE.md).

## Use

```bash
cargo run --release -p tagy-tui -- file.xml
```

Opens an XML, HTML or Markdown file in the terminal to browse and edit. The file changes only when you save.

| Key | In the tree | In the Detail panel |
|---|---|---|
| `↑` `↓` or `k` `j` | previous, next row | choose a line, or scroll |
| `Shift`+`↑`, `Shift`+`↓` | select several Nodes side by side; `X`, `c`, `v`, `t`, `r`, `=` and `d` then act on all | |
| `PgUp` `PgDn`, `Home` `End` or `g` `G` | page, first, last | same |
| `→` or `l` | open; if open, go to the first child | |
| `←` or `h` | close; if closed, go to the parent | |
| `Space` | open or close | |
| `9`, `0` | open all; close all, so that only the first level is left | |
| `1`, `2` | open one more level inside; close, or close the parent | |
| `Backspace` | go to the parent | |
| `Tab` | go to the Detail panel | back to the tree |
| `Enter` or `e` | edit: tag, text, Comment, Declaration | edit the chosen line |
| `a` | insert markup; `Tab` changes the place: after, inside, before | add an Attribute; for a text, wrap it in a tag first |
| `d` or `Del` | delete the Node | delete the Attribute or Trailing comment |
| `n` | | rename the Attribute |
| `/` | search tags, Attributes, text and Comments | same, in the tree |
| `n`, `N` | next, previous match | `n` renames, as above |
| `f` | filter: show only matches and their ancestors, or all | |
| `C` | hide or show all Comments | |
| `K` `J` | move the Node up, down among its siblings | |
| `t`, `T` | wrap in a tag; unwrap | |
| `r` | turn into a comment, or back | |
| `F` | format the whole document: one child per line, indented as `.editorconfig` says or as the file is | same |
| `=` | format the selected Node | |
| `X`, `c`, `v` | cut, copy, also to the system clipboard; insert what was cut or copied. A cut Node takes its comments along | |
| `z`, `y` | undo, redo | same |
| `p` | go to the list of Problems, below the tree; there, `↑` `↓` choose, `m` fixes one that tagy can fix, `Enter` goes to the tree and `Esc` closes it | same |
| `x` | show the text of the file (Raw pane) | same |
| `w` or `Ctrl+S` | save | same |
| `?` | list of all keys | same |
| `i` | hide or show the Detail panel (60 columns and wider) | same |
| `[`, `]`, `\` | make the Detail panel wider, narrower; the default width (60 columns and wider) | same |
| `Esc` | end the search and the filter | back to the tree |
| `M` | mouse off or on, for this run | same |
| `q`, `Ctrl+C` | quit; asks when there are unsaved changes | same |

In the search bar, `Enter` goes to a match, `Tab` turns the filter on or off and `Esc` ends the
search. Searching and hiding never change the file.

A document is checked by itself, when it opens and when you stop for a moment. `▲` marks an Element whose `id` or
`xml:id` another one has too, also on the closed row around it; the title row says how many there are. This changes
nothing and never stops you from saving.

In HTML, `▲` also marks a missing end tag, an end tag that closes nothing, an Attribute that is there twice and a link to
an ID that is not there. `●` is a note: a tag that is no longer part of HTML, or `<P>` with `</p>`, which tagy can fix.

HTML opens whatever is wrong in it, and the tree shows the tags as written. An edit that would change other tags is
refused, as a `<div>` in a `<p>`.

Markdown is CommonMark with the tables, task lists, strikethrough and footnotes of GitHub. The tree has the names of
CommonMark XML, such as `heading` and `item`; a closed row also shows the beginning of its text. tagy writes the marks:
change `level` and the `#` follow. `●` marks a heading that skips a level, which tagy can fix, and `▲` a link to a heading
that is not there. Attributes cannot be added, only `info` to a code block and `title` to a link.

An XML file with a DOCTYPE is also checked against its DTD: `✖` marks what the DTD does not allow. The DTD can be inside the
file, or be Apple's for `.plist` or that of SVG 1.1, which are built in; the terminal also reads one on your computer.
tagy never downloads a DTD: with any other one, `▲` at the root Element says that nothing was compared.

In the Raw pane every letter is typed into the text. The tree follows once the changes are applied:
`Ctrl+S` applies and saves, `Esc` goes back to the tree and asks about changes, `F1` lists the keys.
Text that is not well-formed is never saved.

A file that is not well-formed opens with its errors and a proposed change for each: `a` accepts all
of them, `d` shows the text to fix by hand. The file on disk stays as it is until you save. When there
is no sure fix, the text opens at once with the errors marked.

While typing a change, `Enter` saves, `Ctrl+J` starts a new line and `Esc` cancels. Text is written as typed,
so `<` and `&` are `&lt;` and `&amp;`.

The mouse works too. Click a row to select it, `▸` or `▾` to open or close it, a name or a value in the Detail panel to edit it,
a label of the path, a Problem, or the number of Problems in the title row. Click a label of the bottom row, as `w save`
or `d discard`, to press its key. Double-click a row to open or close it. The wheel scrolls what is under the pointer and
leaves the selection. A click elsewhere while typing saves. Drag the line beside the Detail panel to change its width,
or double-click it for the default one. In the Raw pane, click and drag as in any editor.

While tagy takes the mouse, a plain drag does not select text of the terminal. Hold `Option` in iTerm2, `Fn` in
Terminal.app, `Shift` in Ghostty (inside tmux, the key of the terminal around it), or turn the mouse off with `M`, or start with `--no-mouse`.

Tags, names, values, comments and marks have their own colors, in the tree and in the Raw pane; in the terminal they are
its own blue and green. `NO_COLOR` turns all colors off.

The width and visibility of the Detail panel are kept between runs, in `$XDG_STATE_HOME/tagy/ui`, else in
`~/.local/state/tagy/ui` (on Windows `%LOCALAPPDATA%\tagy\ui`).

The screen is in English or Traditional Chinese, as the system is set; `--lang en` or `--lang zh-TW`
chooses one.

### In the browser

Open **<https://tagy.turkeyang.net/>**. The same editor as a web page, with the same keys and also by mouse: **Format** above the tree
formats the whole document (in the browser without `.editorconfig`), the two buttons beside it open and close all of the tree, double-click to open, click a
name or a value in the Detail panel to edit it, **Fix** at a Problem that tagy can fix, right-click or `⋮` for what can be done with a Node, `Shift` and a click to select several. Drag a row
to move its Node elsewhere; `Esc` stops it. Drop a file on the page or choose **Open**. Files stay on your computer. Chrome saves into the file itself; other
browsers save a copy as a download.

After the first visit it works without a network. It can be installed as an app from the browser's address bar
or menu; installed with Chrome or Edge on a computer, it can open XML, HTML and Markdown files from the file manager
(**Open With**), each in its own window.

The page is in English or Traditional Chinese, as the browser is set; `?` shows the keys and the choice of
the language, which is remembered on this device.

`Ctrl`/`Cmd` with `O`, `S`, `F`, `Z`, `C` and `V` work as in other programs. In the text of the file,
the search is not available: go back to the tree for it.

## Develop

`cargo test` runs the test suite; `cargo check -p tagy-core --target
wasm32-unknown-unknown` checks the wasm target. `cd web && deno task dev` builds the web page and serves it on
<http://localhost:3380/>; it needs Rust, Deno and wasm-pack. More in
[docs/reference/development.md](docs/reference/development.md).

## License

MIT — see [LICENSE](LICENSE).
