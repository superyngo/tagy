# tagy-core M25 and tagy-tui 3: search, filter, hide Comments

Status: Done 2026-12-23; approved the same day, the three questions as recommended

**Goal:** find things in a large file: type a text and step through the **Nodes** that contain it,
show only those **Nodes** and their ancestors, and hide all **Comments**. This is step 4 of the UI
work, core and TUI together (BACKLOG O29).

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` stories 24, 57, 58, "Search and filter"
and "Comments and Remark"; approved design page `02`; rules in
[ui-guide.md](../reference/ui-guide.md).

**Terminology:** two new glossary entries, added in task 1.

- **Match**: a **Node** whose text contains the searched text.
- **Filter**: a view that shows only **Matches** and their ancestors. _Avoid_: search (which only
  finds), hide.

**Not in this plan:** regular expressions, search in one field only, replace.

## Screen

The search bar takes the title row of the tree, so no row is lost. Searching for `price`:

```text
┌────────────────────────────────────────────────────────────────────────────────┐
│ books.xml                                                           tagy 0.0.0 │
│ catalog › book › price                                                         │
│ /price▏                                2/17  filter │ DETAIL PANEL             │
│ ▾ <catalog>                                         │ tag       price          │
│   ▾ <book id="b1" lang="en">                        │ currency  USD            │
│     ▸ <price currency="USD">                        │                          │
│   ▾ <book id="b2" lang="en">                        │                          │
│░    ▸ <price currency="USD">░░░░░░░░░░░░░░░░░░░░░░░░│                          │
│                                                     │                          │
│ enter go to match  tab filter off  esc clear                                   │
└────────────────────────────────────────────────────────────────────────────────┘
```

- `2/17`: the selected **Match** and how many there are; `-/17` when the selected **Node** is none
  of them; `no match` when there are none.
- `filter` shows while the filter is on.
- The found letters stand out in every row, by more than color (`NO_COLOR`).
- With **Comments** hidden and no search, the title is `DOCUMENT TREE   comments hidden`.

## Keys

| Key | Where | Does |
|---|---|---|
| `/` | tree, **Detail panel** | opens the search bar, with the last text if a search is on |
| typing | bar | updates the count, and the rows when the filter is on; the selection stays |
| `Enter` | bar | goes to the tree and selects the next **Match**; stays when on one already |
| `Tab` | bar | turns the filter on or off |
| `Esc`, `Ctrl+C` | bar | ends search and filter |
| `n` `N` | tree | next, previous **Match**; after the last comes the first |
| `f` | tree | turns the filter on or off; with no search, opens the bar with the filter on |
| `Esc` | tree | ends search and filter |
| `C` | tree | hides or shows **Comments** |

`n` in the **Detail panel** still renames an **Attribute**. The other keys work while a
search is on, except where rules 5 and 6 say so.

## Behavior

1. **What is searched:** the row's text as the tree shows it, without `<` and `>`: `id="b1"` finds
   the **Attribute** (question 1). Closed **Elements** are searched too. Upper and lower case are the
   same, in every alphabet. `&amp;` is searched as `&amp;`, since tagy shows source text.
2. **A Match is always something the user can see.** Spaces and line breaks without a row are never
   one. A **Trailing comment** has no row, so its **Match** is the **Node** it belongs to; the
   **Detail panel** shows it. Hidden **Comments** are not searched.
3. **Stepping** opens the closed **Elements** around a **Match**, as the spec says. Typing does not,
   so half-typed words leave nothing open.
4. **Filter** has its own open and closed state; ending it gives the tree back as it was, with the
   selected **Node** in view. An **Element** with a **Match** inside starts open. Any other starts
   closed, and opening it shows everything in it: find a `book`, then look into it.
5. **Turning the filter on** with a **Node** selected that it hides selects the next **Match**. With
   no **Match**, the tree is empty and the keys that change a **Node** do nothing.
6. **Editing under a filter:** an edited or new **Node** stays shown until the search changes, even
   when it no longer matches (question 3). After a delete, the next **Match** is selected.
   `K` and `J` are refused with a reason, since they could jump over **Nodes** nobody sees.
7. **Hiding Comments** removes their rows only: a **Trailing comment** stays in the **Detail
   panel**, and a leading comment still goes along when its **Node** is deleted. When the selected
   **Node** is a **Comment**, the next **Node** with a row is selected. An edit that ends on a
   **Comment** (**Remark**, insert, undo) shows them again, so its result is never invisible.
8. **View state only.** None of this is an undo step, marks the file unsaved or changes a byte.

## Speed

Measured 2026-12-23 on 10 MB with 454,551 texts to search (release, macOS arm64): one full search
takes 9-14 ms, so searching on every typed key fits in 50 ms with the 9-17 ms of a **Snapshot**.

An edit takes up to 39 ms already, so a full search after each one would not fit. An edit searches
only the part it parsed again (M24); the rest keeps its result.

Result (median, key to drawn screen, same 10 MB file and machine): typing 20-39 ms, next and
previous **Match** 19-45 ms, filter on or off 28-41 ms, ending the search 44 ms. Edits during a
search take up to 44 ms, and up to 18 ms with the filter on. Without a search everything takes
about 1 ms longer than before.

## Code

| File | Change |
|---|---|
| `crates/tagy-core/src/tree/search.rs` (new) | whether a **Node** matches and where in its text; the list of **Matches** and its update after an edit |
| `crates/tagy-core/src/tree/view.rs` | `rows`, `has_row` and `fold` know the filter and hidden **Comments** |
| `crates/tagy-core/src/session.rs` | **Intents** `Search(String)` (empty ends it), `NextMatch`, `PreviousMatch`, `ToggleFilter`, `ToggleComments`; selection rules 5-7 |
| `crates/tagy-core/src/snapshot.rs` | `search: Option<SearchState { text, filter, total, current }>`, `comments_hidden`; `ViewRow::matches`, the found places in its text |
| `crates/tagy-tui/src/app.rs`, `field.rs` | the bar as a one-line field in the tree; the keys |
| `crates/tagy-tui/src/ui.rs` | the title row, found letters, hints, the list of keys |

No new dependency.

## Tasks

Each ends in one commit with its docs.

- [x] **1. Core: search and hide Comments.** `Search`, `NextMatch`, `PreviousMatch`,
      `ToggleComments`. → verify: tests first, for tag, **Attribute**, text, CDATA, **Comment**,
      **Declaration** and **Trailing comment**; the update after an edit equals a full search in
      the random edit sequence, undo and redo included; nothing changes the text or `unsaved`.
- [x] **2. Core: filter.** `ToggleFilter` and rules 4-6. → verify: every shown row is a **Match**,
      an ancestor, inside an opened **Match**, or edited; ending it restores rows and folds; the
      random edit sequence runs with the filter and hidden **Comments** switched at random.
- [x] **3. TUI.** Bar, keys, title row, found letters. → verify: key tests on the drawn screen,
      also under 60 columns and with `NO_COLOR`.
- [x] **4. Measure and finish.** The speed test also types in the bar, steps, filters, and edits
      while a search is on; it fails at 50 ms. In a terminal on 10 MB: search, step, filter, edit,
      undo, end, save, and compare the file with the original. → `ARCHITECTURE.md`, `README.md`,
      `CHANGELOG.md`; close O29.

## Risks

- **A selected Node without a row.** Every edit picks what to select by asking which **Nodes** have
  a row, and that answer now depends on the view. The random sequence in task 2 checks after every
  step that the selection has a row, unless the filter found nothing.
- **Speed of an edit at the end of the file during a search.** It has 11 ms to spare. If it does not
  fit, the plan stops there and reports, instead of raising the limit.

## Questions for the owner

Each has a recommended answer, used in this plan.

1. **Search a row's text as shown?** **Recommended: yes**, so that `id="b1"` and
   `book id` find what is on the screen. The spec names the parts one by one (tags, **Attribute**
   names, values, text): then `b1` still works, but `id="b1"` finds nothing.
2. **Does `/` start with the filter off?** **Recommended: yes**, as the spec and the design page
   have it: the tree stays whole, `Enter` and `n` jump, and `Tab` filters. In confy, `/` filters at
   once; the other answer is to do the same here, with `Tab` to turn it off.
3. **Does an edited Node stay in the filtered tree when it stops matching?** **Recommended: yes**,
   until the search changes. Otherwise a **Node** disappears at the moment it is renamed, and it
   looks deleted.
