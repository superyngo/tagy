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

cargo run --release -p tagy-tui -- file.xml                    # run the terminal host
cargo test -p tagy-tui                                         # keys, screens, command line
cargo test --release -p tagy-tui -- --ignored --nocapture --test-threads 1  # speed on a 10 MB file; needs an idle machine
cargo clippy -p tagy-tui --all-targets -- -D warnings          # lint (must be clean before commit)
cargo fmt -p tagy-tui                                          # format

cargo clippy -p tagy-ffi --all-targets -- -D warnings          # lint (must be clean before commit)
cd web                                                         # needs Deno and wasm-pack
deno task build                                                # core, script and styles into web/dist/, then types, lint, format
deno task test                                                 # build, then drive the built core
```

A change in Rust reaches the page only through `deno task build`.
