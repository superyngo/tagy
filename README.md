# tagy

A tree editor for tag-based markup: XML, HTML, and Markdown in one tree model.

Sibling of [confy](https://github.com/superyngo/confy) (key–value config formats); tagy
targets element + attribute trees instead. Scope and vocabulary are in [CONTEXT.md](CONTEXT.md);
current architecture in [docs/reference/ARCHITECTURE.md](docs/reference/ARCHITECTURE.md).

## Use

```bash
cargo run --release -p tagy-tui -- file.xml
```

Opens an XML file in the terminal to browse and edit. The file changes only when you save.

| Key | In the tree | In the Detail panel |
|---|---|---|
| `↑` `↓` or `k` `j` | previous, next row | scroll |
| `PgUp` `PgDn`, `Home` `End` or `g` `G` | page, first, last | same |
| `→` or `l` | open; if open, go to the first child | |
| `←` or `h` | close; if closed, go to the parent | |
| `Space` | open or close | |
| `Backspace` | go to the parent | |
| `Tab` | go to the Detail panel | back to the tree |
| `i` | hide or show the Detail panel (60 columns and wider) | same |
| `Esc` | | back to the tree |
| `q`, `Ctrl+C` | quit | quit |

`NO_COLOR` is respected.

## Develop

`cargo test` runs the test suite; `cargo check -p tagy-core --target
wasm32-unknown-unknown` checks the wasm target.

## License

MIT — see [LICENSE](LICENSE).
