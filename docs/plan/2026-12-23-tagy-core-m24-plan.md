# tagy-core M24: fast edits on large files

Status: Done

**Goal:** on a 10 MB XML file, an edit, undo or redo shows within 50 ms instead of about 0.4 s
(BACKLOG O33). Nothing else changes for the user: same results, same refusals, same bytes saved.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md`, "Edit pipeline" (step 2, reparse only
a part) and "Performance" (one **Intent** to updated **Snapshot** within 50 ms on 10 MB).

**Terminology:** no new glossary entry. "Run" below is a few neighboring **Nodes** under one parent.

## Where the time goes

Measured 2026-12-23: release, macOS arm64, generated 10 MB file with 710,867 **Nodes**, medians. The
machine was also running other work, so read these as proportions; O33's 288 ms is from a quieter one.

| Part of one edit | Time |
|---|---|
| Parse the whole text | 123 ms |
| Build every **Node** again | 161 ms |
| Copy and drop the old **Nodes** and syntax tree | 54 ms |
| Compare every **Node**, list every ID twice | 21 ms |
| Find one **Node** by ID, done several times per edit | up to 9 ms each |
| **Snapshot** afterwards | 18-24 ms |

## What changes

An edit parses only the run it touches, puts the new **Nodes** in place, and moves the positions of
everything after them.

A throwaway prototype did this on the same file. The tree it ended with, positions included, was
the same as a fresh parse of the whole text.

| Edit | Today | Prototype | **Snapshot** after it |
|---|---|---|---|
| Change an **Attribute**; first, middle, last item | 430-660 ms | 7-8 ms | 15-25 ms |
| Delete a child of the root; first, middle, last | not measured | 6-9 ms | the same |

The prototype has no checks, undo or selection, so expect the real edit to be somewhat slower.

### What is parsed

| Intent | Parsed again |
|---|---|
| `EditText`, `EditComment`, `EditDeclaration` | that **Node** |
| `RenameTag`, the **Attribute** Intents | the open and close tag, without the children |
| Insert, delete, `Move`, **Wrap**, **Unwrap**, **Remark**, un-**Remark** | the **Nodes** replaced, and the plain text on either side of them |
| `MoveTo` | two runs: where it was, where it goes |
| Undo, redo | the run the step changed |

- **Smaller than the spec says.** The spec reparses the smallest **Element** around the edit. For a
  child of the root that is the whole file, and long flat lists are the usual large file (question 1).
- **Why a run is enough.** Between two pieces of markup, XML content parses the same wherever it
  stands. Plain text is the only thing that joins its neighbor, so the run includes it.
- **Fallback, as in the spec.** When the run does not parse on its own, the whole document is
  parsed as today. So refusals keep their messages, and take as long as today.

### What stays slow

- **Wrap**, **Unwrap**, **Remark** and moving a very large **Element** take time in proportion to its size.
- Adding, removing or changing **Comments** and **Declarations** outside the root **Element** parses
  the whole file, as today (question 2).
- An undo that jumps to a far place makes `tagy` take two **Snapshots**, so it may be slightly over
  50 ms. `End` does the same today, in about 41 ms.

## Code

| File | Change |
|---|---|
| `src/edit.rs` | `apply` and `apply_structural` work on a run and return the change instead of a whole new text and tree; the ID rules in `splice` and its shapes stay and get the run's **Nodes** |
| `src/tree/node.rs` | move the positions in a **Node** |
| `src/session.rs` | `commit` puts the change in place; each **Intent** finds its **Node** once; the copies of all **Nodes** go |
| `src/history.rs` | a step also holds where its run is; its IDs cover the run, not the document |

- Everything that can refuse happens before anything is changed. `MoveTo` is two edits: when the
  second is refused, the first is taken back.
- No public type or function changes, so `tagy-tui` needs no change. No new dependency.

## Risk

A position that is off by one would make a later edit change the wrong bytes. So in debug builds,
which includes every test, each edit, undo and redo is followed by a full parse and the two trees must
match in kind, content and position. Release builds do not pay for it.

## Tasks

One commit each.

- [x] **1. The safety net, before any change.** The debug check above; a test over every list of up to
      four siblings (**Elements**, **Comments**, text, blanks) with every structural **Intent**, then
      undo and redo, and up to five as an ignored test. → verify: all pass on today's code; a
      position broken on purpose is caught.
- [x] **2. Content edits on a run.** Text, **Comments**, **Declarations**, tags, **Attributes**, and
      their undo and redo. → verify: all tests pass unchanged; the root's own **Attribute**; Chinese
      text and CRLF before and inside the edit; a refused edit leaves text, tree and undo as they were.
- [x] **3. Structural edits on a run.** → verify: all tests pass unchanged; the first, last and only
      child; text on both sides; a refused `MoveTo` leaves everything as it was.
- [x] **4. Measure and close.** The speed test in `crates/tagy-tui/src/ui.rs` fails when an edit, a
      delete or an undo in view takes 50 ms or more, at the start and end of the file. Run `tagy` in a
      terminal on 10 MB: edit, delete, undo, save, and compare with the original. → verify: those
      medians under 50 ms and no slower keys than before; `ARCHITECTURE.md`, `CHANGELOG.md`, plan
      index; close O33. Each commit: tests, clippy, format and wasm build clean.

## Not in this plan

- A faster **Snapshot** or faster loading. Both meet their targets.
- Speed in the browser, which cannot be measured before `web/` exists (O31).

## Owner decisions (2026-12-23)

The owner accepted both recommendations.

1. **Parse the run instead of the smallest Element the spec names?** Recommended: yes. Otherwise
   inserting, deleting or moving a child of the root stays at about 0.4 s.
2. **Leave the edits under "What stays slow" as they are?** Recommended: yes. They are rare, and no
   slower than today. The alternative is more code for the part of the file outside the root.

## Result

2026-12-23. From key to drawn frame on 10 MB, medians of 11 (release, macOS arm64):

| | First child of the root | Last |
|---|---|---|
| Edit a tag | 29 ms | 20 ms |
| Delete | 29 ms | 39 ms |
| Undo, redo | 29 ms | 39 ms |

- In `tagy` in a terminal, an edit, delete or undo took 26-39 ms. The saved file differed from the
  original only in the two edited lines, and was the same again after undoing both.
- Other keys take as long as before, measured side by side.
- About 220,000 operations, on small lists of siblings and in random sequences, gave the same text,
  IDs, selection and refusals as the version before M24.
- All tests of both crates pass, with clippy, format and wasm clean. One exception on the way: the
  commit of task 2 had a clippy complaint in a test, fixed in the commit of task 3.

Beyond the plan: the Session also remembers where the selected **Node** is. Without that, a delete at
the end of the file took 61 ms, since the view scrolls and `tagy` takes two **Snapshots**.

Two older bugs came up, are recorded, and are not fixed here: `MoveTo` panics on a blank moved beside
the root (O47), and an empty **Comment** or CDATA text cannot be edited (O48). One result is no
longer the same because of O48: typing only spaces into such a **Comment** used to put them at the
start of the file, and is refused now.
