# tagy-core M28: open and close the whole tree, or one level

Status: Done 2026-12-24. Approved with the recommended answer to both questions

**Goal:** open or close the whole **Document tree** at once, or level by level, with the keys that confy has;
on the web page also with two buttons (BACKLOG O59).

**Source of truth:** story 79 and "View rows and collapse" in the
[document-tree spec](../spec/2026-11-27-document-tree.md); in confy, `README.md` "Keybindings" and
`Session::expand_all`, `collapse_all`, `expand_level`, `collapse_level`.

**Not in this plan:** buttons for one level (confy has none); mouse in the terminal (O37); keeping what is open
after the file is closed.

## Keys and buttons

| Key | Does | Button on the web page |
|---|---|---|
| `9` | opens all | yes |
| `0` | closes all | yes |
| `1` | opens one more level inside the selected **Element** | no |
| `2` | closes the selected **Element**; if it is closed or a **Leaf node**, closes its parent and selects that | no |

None of these keys does anything in tagy today. The two buttons stand in the search row and look like confy's
(two arrows down, two arrows up). `▴ ▾` there already mean previous and next match.

## Behavior

1. **The root stays open.** confy's root has no row and is always open. In XML the root **Element** has a row, so
   closing it too would leave one line. `0` and `2` therefore leave it open, and the first level stays in view.
   `←` and `Space` can still close it.
2. **`9` opens text too.** An **Element** with **Mixed content** is closed at first; "all" includes it.
3. **`1`** opens the closed **Elements** of the nearest level that has any, and all above them, inside the selected one.
4. **The selection stays in view.** When its row goes away, the nearest **Element** above that has a row is
   selected, as when closing one **Element** today.
5. **With the Filter on**, all four act on what it shows. They bring no hidden **Node** back, and the tree is as
   before when the **Filter** ends.
6. **View only.** The file, "not saved" and undo do not change. In the **Raw pane** the digits are typed.

## Tasks

- [x] **1. Design.** The two buttons in the search row of design page `09`, wide and narrow.
      Verify: screenshots. **The owner approves before any web code.**
      *2026-12-24: drawn. In the search row the field gets too short on a phone. The title row above it has room,
      as in the **Raw pane**, so the page draws the buttons there. The owner chose the title row.*
- [x] **2. Core.** Four **Intents** in `session.rs`, with the state in `tree/view.rs`. Verify: tests for each rule
      above; the text and undo stay the same; under 50 ms with 10 MB, drawing included.
      *2026-12-24: done. With 10 MB in the terminal: open all 14 ms, close all 21, open a level 29, close a level 18.*
- [x] **3. Terminal.** The keys, the list of keys in both languages. Verify: `cargo test`, and by hand in `tmux`.
- [x] **4. Web page.** The keys, the buttons, the list of keys in both languages. Verify: `deno task test` in Chrome
      and Firefox, `deno task speed`, a screenshot.
      *2026-12-24: done. With 10 MB in Chrome and Firefox: open all 32 and 35 ms, close all 29 and 25; one level is
      faster. The older actions are as slow as before in Firefox, measured against the build before this one.*
- [x] **5. Finish.** `README.md`, `ui-guide.md`, `ARCHITECTURE.md`; close O59; push, and check the public page.

## Risks

- With 10 MB, `9` gives far more rows than any action until now. If it is over 50 ms, the owner decides with the
  measured time.
- The search row is already full in a narrow window. Task 1 shows what gives way.

## Questions

1. Does the root stay open (rule 1)? Recommended: yes.
2. Does `9` also open text (rule 2)? Recommended: yes, as in confy. Otherwise it stops at the **Elements** that
   hold text, which is how a file looks when it is opened.
