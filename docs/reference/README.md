# Reference

Current behavior only. Anything historical — a superseded design, a shipped plan, a resolved
investigation — lives in `../spec/`, `../plan/`, `../debug/`, or `../audit/`, not here.

- **[glossary.md](glossary.md)** — canonical vocabulary; read first.
- **[words-zh-tw.md](words-zh-tw.md)** — what things are called on a Chinese screen.
- **[ARCHITECTURE.md](ARCHITECTURE.md)** — workspace, `tagy-core` and `tagy-tui` module layout.
- **[development.md](development.md)** — build, test, lint and format commands.
- **[ui-guide.md](ui-guide.md)** — UI baseline rules, host order, and which skill file to load when.

Machine-checked: `cargo test` (both crates) and
`cargo check -p tagy-core --target wasm32-unknown-unknown`, run locally — no CI workflow yet.

See also [`../adr/`](../adr/README.md) for decision records.
