# Development

Build and test commands for the workspace. Workspace and module layout are in
[ARCHITECTURE.md](ARCHITECTURE.md).

## Build and test

```bash
cargo test -p tagy-core                                        # unit + integration tests
cargo test -p tagy-core -- --ignored                           # + corpus conformance checks
cargo check -p tagy-core --target wasm32-unknown-unknown       # wasm target builds
cargo clippy -p tagy-core --all-targets -- -D warnings         # lint (must be clean before commit)
cargo fmt -p tagy-core                                         # format
```
