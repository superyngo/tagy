# tagy

A tree editor for tag-based markup: XML, HTML, and Markdown in one tree model.

Sibling of [confy](https://github.com/superyngo/confy) (key–value config formats); tagy
targets element + attribute trees instead. Scope and vocabulary are in [CONTEXT.md](CONTEXT.md);
current architecture in [docs/reference/ARCHITECTURE.md](docs/reference/ARCHITECTURE.md).

`cargo test -p tagy-core` runs the test suite; `cargo check -p tagy-core --target
wasm32-unknown-unknown` checks the wasm target.

## License

MIT — see [LICENSE](LICENSE).
