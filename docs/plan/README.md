# Plans

Task-by-task implementation plans derived from a spec. Every file here is a historical record: frozen once it lands, dated by when it was
written, never rewritten. Current behavior lives in [`../reference/`](../reference/README.md).

The living backlog is [BACKLOG.md](BACKLOG.md) — undated, never frozen while work is open.
Older Done rows archive to [BACKLOG-done.md](BACKLOG-done.md).

## In progress

| Date | Document | Status |
|---|---|---|
| 2026-12-30 | [Syntax colors in the tree and the Raw pane](2026-12-30-syntax-colors-plan.md) | Waiting for approval |

## Landed

| Date | Document | Status |
|---|---|---|
| 2026-11-30 | [O4 spike: parsers and XSD validation](2026-11-30-o4-spike.md) | Done |
| 2026-12-07 | [tagy-core M1: workspace, Document tree, read-only Session](2026-12-07-tagy-core-m1-plan.md) | Done |
| 2026-12-07 | [tagy-core M2: the Edit pipeline and three mutating Intents](2026-12-07-tagy-core-m2-plan.md) | Done |
| 2026-12-07 | [tagy-core M3: Comment/Declaration content edits, RenameAttribute](2026-12-07-tagy-core-m3-plan.md) | Done |
| 2026-12-07 | [tagy-core M4: InsertNode and DeleteNode Intents](2026-12-07-tagy-core-m4-plan.md) | Done |
| 2026-12-07 | [tagy-core M5: Wrap and Unwrap Intents](2026-12-07-tagy-core-m5-plan.md) | Done |
| 2026-12-08 | [tagy-core M6: Remark and Unremark Intents](2026-12-08-tagy-core-m6-plan.md) | Done |
| 2026-12-08 | [tagy-core M7: Move (up/down) Intent](2026-12-08-tagy-core-m7-plan.md) | Done |
| 2026-12-08 | [tagy-core M8: Copy and Cut](2026-12-08-tagy-core-m8-plan.md) | Done |
| 2026-12-09 | [tagy-core M9: Extent — Trailing blank lines for Delete and Cut](2026-12-09-tagy-core-m9-plan.md) | Done |
| 2026-12-09 | [tagy-core M10: Extent — leading comments for Delete and Cut](2026-12-09-tagy-core-m10-plan.md) | Done |
| 2026-12-09 | [tagy-core M11: Move into another parent](2026-12-09-tagy-core-m11-plan.md) | Done |
| 2026-12-09 | [tagy-core M12: Extent — Trailing blank lines for MoveTo](2026-12-09-tagy-core-m12-plan.md) | Done |
| 2026-12-09 | [tagy-core M13: Extent — leading comments for MoveTo](2026-12-09-tagy-core-m13-plan.md) | Done |
| 2026-12-09 | [tagy-core M14: Extent — Trailing blank lines for Move (Up/Down)](2026-12-09-tagy-core-m14-plan.md) | Done |
| 2026-12-09 | [tagy-core M15: Extent — leading comments for Move (Up/Down)](2026-12-09-tagy-core-m15-plan.md) | Done |
| 2026-12-10 | [tagy-core M16: View rows hide whitespace-only line-break Text nodes (W7)](2026-12-10-tagy-core-m16-plan.md) | Done |
| 2026-12-10 | [tagy-core M17: Trailing comment — detection, row-hiding, query surface](2026-12-10-tagy-core-m17-plan.md) | Done |
| 2026-12-10 | [tagy-core M18: Extent — Trailing comment for Delete and Cut](2026-12-10-tagy-core-m18-plan.md) | Done |
| 2026-12-10 | [tagy-core M19: Extent — Trailing comment for MoveTo](2026-12-10-tagy-core-m19-plan.md) | Done |
| 2026-12-10 | [tagy-core M20: Extent — Trailing comment for Move (Up/Down)](2026-12-10-tagy-core-m20-plan.md) | Done |
| 2026-12-23 | [tagy-core M21: Snapshot for a tree view](2026-12-23-tagy-core-m21-plan.md) | Done |
| 2026-12-23 | [tagy-tui 1: read-only terminal host](2026-12-23-tagy-tui-1-plan.md) | Done |
| 2026-12-23 | [tagy-core M22: undo, redo, and edits that are safe to save](2026-12-23-tagy-core-m22-plan.md) | Done |
| 2026-12-23 | [tagy-core M23: a Trailing comment after a space](2026-12-23-tagy-core-m23-plan.md) | Done |
| 2026-12-23 | [tagy-tui 2: edit and save](2026-12-23-tagy-tui-2-plan.md) | Done |
| 2026-12-23 | [tagy-core M24: fast edits on large files](2026-12-23-tagy-core-m24-plan.md) | Done |
| 2026-12-23 | [tagy-core M25 and tagy-tui 3: search, filter, hide Comments](2026-12-23-search-filter-plan.md) | Done |
| 2026-12-23 | [tagy-core M26 and tagy-tui 4: Raw pane and Repair](2026-12-23-raw-pane-repair-plan.md) | Done |
| 2026-12-23 | [tagy-core M27, tagy-ffi and web 1: tagy in the browser](2026-12-23-web-plan.md) | Done |
| 2026-12-24 | [tagy in Traditional Chinese](2026-12-24-traditional-chinese-plan.md) | Done |
| 2026-12-24 | [web 2: a public address, an installed app, and working offline](2026-12-24-web-public-offline-plan.md) | Done |
| 2026-12-24 | [tagy-core M28: open and close the whole tree, or one level](2026-12-24-open-close-tree-plan.md) | Done |
| 2026-12-24 | [tagy-core M29: complete the XML editing](2026-12-24-xml-editing-gaps-plan.md) | Done |
| 2026-12-24 | [tagy-core M30: Format](2026-12-24-format-plan.md) | Done |
| 2026-12-25 | [tagy-core M31: Lint and the Problems list](2026-12-25-lint-plan.md) | Done |
| 2026-12-25 | [tagy-core M32: Validate against a DTD](2026-12-25-validate-dtd-plan.md) | Done |
| 2026-12-25 | [tagy-core M33: Keep the list of rows between Snapshots](2026-12-25-kept-rows-plan.md) | Done |
| 2026-12-25 | [tagy-core M34: HTML](2026-12-25-html-plan.md) | Done |
| 2026-12-25 | [tagy-core M35: Markdown](2026-12-25-markdown-plan.md) | Done |
| 2026-12-26 | [tagy-tui: the mouse, and the width of the Detail panel](2026-12-26-tui-mouse-plan.md) | Done |
| 2026-12-26 | [tagy-core M36: Move sets its IDs itself, and drag a Node](2026-12-26-move-drag-plan.md) | Done |
| 2026-12-27 | [tagy-core M37: Validate against an XSD](2026-12-27-validate-xsd-plan.md) | Put off |
| 2026-12-30 | [Close all to the first level, and edit the name of an Attribute in its place](2026-12-30-close-all-attribute-name-plan.md) | Done |
