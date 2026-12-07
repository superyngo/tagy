---
status: implemented (2026-12-07)
---

# Workspace splits into tagy-core, tagy-tui, tagy-ffi, web/, and tagy-tauri

Every host (terminal, web, desktop/mobile) must share one parse, edit, and Document tree model —
confy's own architecture already solved this split for a different markup, and reusing it avoids
re-deriving the seam from scratch. `tagy-core` is pure Rust: parsing, the Document tree, the
Session seam, lossless editing, Format/Lint/Validate, and every piece of editor state; no file
I/O, no C dependency, and it must build for `wasm32-unknown-unknown` so the same core runs
natively (`tagy-tui`, ratatui) and inside a browser or webview (`tagy-ffi`, wasm-bindgen, behind
`web/`'s TypeScript UI; `tagy-tauri` wraps that web UI for desktop and mobile, doing only native
file I/O — editing itself still runs in the in-webview wasm core, not in Tauri's Rust side).

Alternatives considered and rejected:

- A single native-only crate (TUI plus a later native GUI, no wasm target): would need a second,
  divergent core once a web or Tauri host is wanted, instead of one core all hosts share.
- A web framework built directly against a server-side or Node-hosted parser, no wasm core: would
  fork the parse/edit logic between the native and web hosts from day one — the exact problem the
  wasm core avoids.

This decision was first recorded as BACKLOG W11 (2026-11-27), exploration-stage until first code
landed. `tagy-core` M1 is that first code (`docs/plan/2026-12-07-tagy-core-m1-plan.md`), promoting
it here.
