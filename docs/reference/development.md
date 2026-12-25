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
deno task test                                                 # build, then drive the core, and the page in Chrome and Firefox
deno task speed                                                # build, then time each action on a 10 MB file; needs an idle machine
deno task icons                                                # draw web/icons/ again, after the app icon has changed
deno task dev                                                  # build, then serve on http://localhost:3380/
```

A change in Rust or TypeScript reaches the page only through `deno task build`; a running `deno task dev`
then serves it after a reload. The bottom of the **Keys** window says which commit was built. Without the
server the page still opens, from what the browser kept. The tests need Google Chrome and Firefox in `/Applications`.
`deno task speed` fails on three actions in Firefox, 51-58 ms; 51-54 ms was accepted (BACKLOG O31).
It also fails there on opening the **Problems list** within 300 ms after an edit, 54-55 ms; accepted by the owner, 2026-12-25.
With **Validate** that is 53 ms in Chrome and 56-58 ms in Firefox, and 52 and 64-66 ms for an SVG file (BACKLOG O71).
Deno installs the packages into `web/node_modules/` by itself; `esbuild` looks for them there.

The server listens on all interfaces. The macOS firewall blocks `deno` from other devices unless it is
allowed there; a proxy on the same computer, as `tailscale serve`, is not affected. Over plain HTTP from
another device Chrome gives no access to the file, so Save becomes a download; HTTPS avoids that. The
owner's machines reach it by HTTPS on port 13380, on the tailnet and through realme.

## The public page

Its address is `https://tagy.turkeyang.net/` (`wrangler.toml`). **Each push to `main` is
public**, except when only `docs/` or `design/pages/` changed: Cloudflare runs
`web/cf-build.sh`, then `npx wrangler deploy`. To start it by hand:
`cf builds create <tag> --branch main`, with the `id` that `cf workers get tagy` gives.
The script installs fixed versions of Rust, `wasm-pack` and Deno. After an update on this computer, change them
there too, with the checksums. It runs only the tests that need no browser, so run `deno task test` before a push.
