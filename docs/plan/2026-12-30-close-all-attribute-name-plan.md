# Close all to the first level, and edit the name of an Attribute in its place

Status: Done 2026-12-30. Approved 2026-12-30

**Goal:** "close all" leaves only the rows of the first level (BACKLOG O74); the name of an **Attribute** is edited
where it stands (O75). In the web page and the terminal.

**Decided by the owner, 2026-12-30:**

- `2` can close the root too. This and O74 replace rule 1 and the answer to question 1 of the
  [O59 plan](2026-12-24-open-close-tree-plan.md).
- A new **Attribute** also asks for its name in the place of the name.
- Syntax colors (O76) come after this, with their own plan: first by syntax, by meaning later.
- Each of O74, O75 and O76 is pushed when it is done, so that the owner can try it on the public page. The owner's
  word covers these three; other pushes are asked for as before.

**Not in this plan:** O76; a menu in the terminal (O73); editing the word "tag" in the first line of the panel.

## Behavior

### Close all (O74)

1. `0` and the button close every **Element**, also at the top. XML keeps the row of the root, and those of a
   **Declaration** or comment beside it. Markdown keeps its outermost blocks.
2. `2` closes the selected **Element**; if it is closed or a **Leaf node**, its parent, now also when that is at the top.
3. The selection goes to the **Element** at the top that holds it.
4. `1` on the closed root opens one level: what `0` shows today.
5. A file opens as before. With the **Filter** on, the same rules act on what it shows.

### Name of an Attribute (O75)

1. A click on the name edits the name, a click on the value the value. `n`, `Enter`, `e` and the menu stay.
2. The box stands in the place of the name. The value stays in view at its right and cannot be typed in meanwhile.
   While a name is edited its column is wider, up to half of the panel; then it is as before.
3. "+ Attribute" gives an empty box in the place of the name. `Enter` or `Tab` goes on to the value, as today.
4. A refusal is below the line, and what was typed stays, as today.
5. In Markdown the names are fixed: a click on one chooses the line, as today, and shows no text cursor.
6. In the terminal a click on a name only chose the line until now. To delete by mouse and key: click, `Esc`, `d`.

## Tasks

- [x] **1. Close all.** `collapse_all` and `collapse_level` in `crates/tagy-core/src/session.rs`; no change in the hosts.
      Tests in `snapshot.rs`, `search.rs`, `lint.rs`, `markdown.rs` and the browser test follow the new rules.
      `README.md`, `ARCHITECTURE.md`. Verify: tests for each rule, with XML, HTML and Markdown and with the **Filter**
      on; by hand in the terminal; in Chrome and Firefox; `deno task speed` under 50 ms for `0`. Commit, push, and
      check the public page.
      *2026-12-30: done. Close all takes 12-13 ms with 10 MB in the browser, closing one level 19-20.*
- [x] **2. Design.** The states of the name on design page `10`: edited, new, refused, and in a narrow window.
      Verify: screenshots. **The owner approves before any code of task 3 or 4.**
      *2026-12-30: drawn, and approved by the owner.*
- [x] **3. Web page.** `field.ts` (box, then value), `detail.ts` (the name can be clicked), `app.ts` (the click).
      Verify: `deno task test` in Chrome and Firefox: click on name and value, rename, new, refusal, `Esc`, a long
      name, Markdown; a screenshot against the design page.
- [x] **4. Terminal.** `draw_field` in `ui.rs`, the click in `mouse.rs`. Verify: `cargo test -p tagy-tui` with the
      same cases, wide characters and a narrow panel; by hand in `tmux`.
- [x] **5. Finish.** `README.md`, `ui-guide.md`; close O74 and O75. Commit, push, and check the public page.

Before each commit: `cargo test`, clippy without a warning, changelog.

## Risks

- A long name does not fit in half of the panel. On the web page the box grows by lines, as for a value; in the
  terminal as `Field` does today.
- A click on a name now opens a box where it only chose the line. `Esc` leaves it without a change.
