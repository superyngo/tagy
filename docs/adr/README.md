# Architecture Decision Records

One file per decision that was expensive to reach and would be expensive to reverse. An ADR
records *why* and which alternatives were rejected; it is a historical record, never edited.
Current behavior lives in [`../reference/`](../reference/README.md).

| # | Decision | Status |
|---|---|---|
| [0001](0001-tagy-architecture.md) | Workspace splits into tagy-core, tagy-tui, tagy-ffi, web/, tagy-tauri | Implemented |
| [0002](0002-codemirror-in-the-raw-pane.md) | The web Raw pane is CodeMirror, with a second copy of the text | Implemented |
