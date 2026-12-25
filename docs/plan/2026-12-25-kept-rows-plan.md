# tagy-core M33: Keep the list of rows between Snapshots

Status: Done; approved by the owner 2026-12-25

**Goal:** with 10 MB, opening the **Problems list** right after an edit takes less than 50 ms in Chrome and Firefox
(BACKLOG O71). The owner chose this before the push of the [Validate plan](2026-12-25-validate-dtd-plan.md), 2026-12-25.

**Not in this plan:** a faster search, or hiding and showing comments: there the rows do change. A faster **Lint** or
**Validate**. Anything the user sees or can do.

## Why it is slow

Each **Snapshot** walks the whole tree to list its rows, 9 ms as wasm with 10 MB. Opening the list takes several
Snapshots, but the rows are the same in all of them.

## What was measured

Measured 2026-12-25 with a trial that was thrown away, `web/tests/speed.ts`, 10 MB, median in ms:

| | Chrome now | Chrome trial | Firefox now | Firefox trial |
|---|---|---|---|---|
| edit, then open the list: no DTD | 53 | 19-20 | 57 | 19 |
| the same, `.plist` | 39 | 16 | 46 | 16 |
| the same, SVG | 53 | 30 | 64 | 33 |
| **Filter** off | 30 | 17 | 31 | 17 |
| search, one more letter | 40 | 40-41 | 53 | 53 |
| hide comments | 42 | 41-42 | 56 | 54 |
| show comments | 40 | 39-40 | 52 | 51-52 |

So the last three stay a little over 50 ms in Firefox, as before Validate.

## Approach

1. `view::rows` gives a list that owns its rows: Node ID, depth, fold, index among the siblings, and the row of the
   parent. The **Node** of a row is found through its parents, only for the rows in the window. The list is made in one
   pass: making it from the old one cost Firefox 10 ms more in the trial.
2. `Session` keeps this list from the first Snapshot that needs it. No host changes.
3. It is thrown away by every **Intent**, except those that only select, **Lint** and `ResourceLoaded`. It is also
   thrown away where the rows change outside of that: an Element opens or closes, the **Filter** has to show one more
   Node, and `finish`, which every edit goes through. **Cut** is no Intent; the trial forgot it, and check 1 found it.

## Risk

A list that is kept too long shows wrong rows. So each Snapshot of a debug build makes the list again and compares.
All tests run in a debug build, so each of them checks this. A release build does not compare.

## Steps

- [x] **1. The core.** The list, where it is thrown away, and the comparison. One new test: after each kind of action,
  with and without the **Filter**, a Snapshot is what it was before this plan. All Rust and web tests, clippy.
- [x] **2. Times and documents.** `deno task speed`; the numbers in `development.md` and in the Validate plan;
  `ARCHITECTURE.md`; O71 and O62 to Done; both plans to Landed.
- [x] **3. Push**, and check the build and the public page. The owner approved the push 2026-12-25, for after this.

One commit for each of 1 and 2.

**Task 1, 2026-12-25.** 439 Rust tests and the web tests pass. The new test fails when any one of the four places that
throw the list away is taken out. Opening and closing all needs no place of its own: only an **Intent** does it.

**Task 2, 2026-12-25.** The times are those of the trial: 19-20 ms without a DTD, 15-17 ms for `.plist`, 30 ms in Chrome
and 33 ms in Firefox for SVG. In Firefox a search and hiding or showing comments stay at 51-56 ms. One of five runs stopped
in Firefox at a click of the script (O72).
