# tagy-core M35: Markdown

Status: In progress. Approved by the owner 2026-12-25, all questions as recommended

**Goal:** `.md` and `.markdown` files open as a tree, and are edited and checked, in the terminal and on the web page
(BACKLOG O64).

**Source of truth:** stories 3, 4, 41, 75 and 85 to 87 of the [Document tree spec](../spec/2026-11-27-document-tree.md);
stories 14, 26, 28, 34 and 35 of the [Format and Lint spec](../spec/2026-11-30-format-and-lint.md).

**Not in this plan:** **Format** and **Validate** for Markdown, as the specs say; the key-value editor for **Front
matter** (W10); **XML export** (W1); a rendered preview; closing all that stands under a heading: headings and paragraphs
are side by side, as in CommonMark. Math, `[[wiki links]]`, `[!NOTE]` and addresses without `<>` stay plain text.

## What was measured

Measured 2026-12-25 with a trial that was thrown away: 2,273 different Markdown files from the owner's repos, and 19,630
from the whole computer, most of them from installed packages. The parser was `pulldown-cmark`, which the spec chose.

| | Owner's 2,273 | All 19,630 |
|---|---|---|
| same tree as a second parser (`comrak`) | 2,237 | 19,518 |
| have **Front matter**, all of it YAML | 662 | 3,060 |
| have a table | 839 | 4,760 |
| have a task list | 156 | 702 |
| have another tree when tables, strikethrough, task lists and footnotes are off | 943 | 5,173 |
| have a text that goes over several lines | 1,518 | 11,836 |
| have a heading that skips a level | 43 | 676 |
| have a link to a missing anchor | 2 | 145 |

- **A block can be parsed alone.** Of 78,565 blocks at the top level, all but 19 give the same tree alone as in their
  file, when the parser is told the link definitions of the file. 15 of the 19 are lists that end in an empty item, 4 are
  indented lists. So an edit seldom needs the whole file parsed.
- **Speed:** 10 MB are parsed in 46 to 72 ms (native).
- **Size:** the package adds about 256 KB to the wasm, 74 to 92 KB of it compressed.
- **Places:** a few places the package gives are not exact: the box of a task stands before its paragraph, and some
  items in lists with tabs begin one byte before the item above ends. The trial found both kinds; tagy has to put them right.

## Behavior

### The tree

1. **Names** are those of **CommonMark XML**: `heading`, `paragraph`, `block_quote`, `list`, `item`, `code_block`,
   `html_block`, `thematic_break`, `emph`, `strong`, `link`, `image`, `code`, `html_inline`, `linebreak`. For what GitHub
   adds: `table`, `table_header`, `table_row`, `table_cell`, `strikethrough`, `footnote_reference`,
   `footnote_definition`. `document` gets no row.
2. **Attributes** say what the marks say: `level` of a heading; `type`, `start` and `tight` of a list; `completed` of a
   task; `info` of a code block; `destination` and `title` of a link or an image.
3. **Any file opens**, and there is no **Repair**. An empty file opens as text, as with HTML.
4. **Front matter** at the very start is one **Declaration**, `yaml` or `toml`. Without its closing line it is none.
5. A **link definition**, `[name]: address`, is a **Declaration** too. CommonMark XML leaves it out, but then a part of
   the file would have no row.
6. An HTML comment is a **Comment**. Other HTML is text inside `html_block` or `html_inline`; its tags are no tree.
7. Text stays as written: `\*` and `&amp;` are shown so.
8. In an item without blank lines the text stands right in the `item`, without a `paragraph`.
9. An **Element** that holds only text and marks inside a line is closed at first. Everything else is open.

### Editing

10. An edit is refused when it changes a **Node** it is not meant to change, as in HTML: so text cannot become a list by
    accident, and two lists do not become one when the paragraph between them is deleted. Markup in the field of a text
    is refused as in XML; inserting and the **Raw pane** take it.
11. Blocks that are inserted, pasted or moved have a blank line around them. Items of a list without blank lines get
    none.
12. What goes into a quote or an item gets the `>` or the indentation of its place, also when it is moved there.
13. **Remark** puts `<!--` and `-->` on their own lines around blocks. It is refused where the text has `-->` inside.
14. A link definition or a footnote that is in use cannot be deleted: its links would become text.
15. A single cell can be changed and emptied, but not moved, added or deleted; a row can.
16. An action that would need an automatic **Wrap** is refused (story 41), and so are **Format** and renaming a tag. Each
    says why.

### Lint

17. Note (●): a heading more than one level below the heading before it. The **Lint fix** sets it to one below. The first
    heading of a file can have any level.
18. Warning (▲): a link to a missing anchor. Anchors are made of the headings as on GitHub: lower case, `-` for a space,
    no punctuation, `-1` for the second of the same name. An `id` or `name` in HTML counts too.

## Questions for the owner

Answered 2026-12-25: all as recommended.

| # | Question | Recommended |
|---|---|---|
| 1 | The spec names only CommonMark, which has no tables, task lists, strikethrough or footnotes. A table would be one paragraph of text. | Read these four, as GitHub does. 943 of your 2,273 files need it |
| 2 | A closed row shows the tag and its **Attributes**. In Markdown nearly every row would be only `paragraph` or `item`. | Show the beginning of the text behind the tag, in a paler color. Only for Markdown now. You see a picture before it is built into the terminal and the web page |
| 3 | A paragraph is often written over several lines. CommonMark XML has a **Node** for each line and for each line break. | One text for all of it, with the line breaks inside. Otherwise a paragraph of five lines has nine rows |
| 4 | Which **Attributes** can be changed? They are not written as such in the file; tagy has to write the marks. | `level`, `info`, `destination`, `title` and `completed`. The others are shown only. None can be added or renamed, and only `info` and `title` can be removed |
| 5 | Which tags can a **Wrap** put around something, and an **Unwrap** take away? | `emph`, `strong` and `strikethrough` around text, `block_quote` around blocks. **Unwrap** also turns a `link` into its text. Everything else is refused |
| 6 | The parser needs `pulldown-cmark` 0.13.6 (MIT), with three small packages: `bitflags`, `memchr`, `unicase`. | Use it. The spec chose it. Markdown has very many special cases, and writing them ourselves would bring many mistakes |
| 7 | The installed web app can also be offered by the system for opening `.md` files. | Yes, as for HTML |

## Tasks

Each ends with its tests, documents and one commit.

- [x] **1. The parser and the tree.** Behavior 1 to 9 in `crates/tagy-core/src/syntax/markdown.rs`; not reachable from a
      host yet. It makes the **Nodes** straight from what the package gives, with their places in the file; a syntax
      tree of its own, as for XML, would have no reader. Verify: the 652 examples of CommonMark; on the owner's files each
      place lies inside its parent and after its sibling, and the trees are again those of the trial; load time with 10 MB;
      size of the wasm.
- [x] **2. Changing content.** The **Session** knows the format, and behavior 9 decides its rows. Text, the
      **Attributes** of question 4, **Comments**, **Declarations**, the **Raw pane**. Only the block around the edit is parsed again. Verify: a test for each, refused ones too; random edits, each
      compared with a new load; undo gives back every byte; size of the wasm.
- [x] **3. Changing the structure.** Insert, delete, move, cut, paste, **Remark**, **Wrap** and **Unwrap**, with behavior
      11 to 16. Verify: as in task 2, also inside quotes and nested lists; on the owner's files no random edit changes
      another **Node**.
- [x] **4. Lint and the Lint fix.** Behavior 17 and 18. Verify: for each rule one test that finds it and one that does
      not; the fix and its undo; the numbers of the trial on the owner's files.
- [x] **5. Design** of the rows of question 2, in the terminal, on a wide window and on a phone. Verify: screenshots.
      **The owner approves before task 6.**
- [x] **6. The terminal.** Opens the files; the rows as designed; the new reasons in both languages. Verify: tests, and by
      hand in `tmux`.
- [x] **7. The web page.** Opening, the installed app, the rows. Verify: tests in Chrome and Firefox.
- [x] **8. Finish.** `deno task speed` with 10 MB of Markdown; documents; close O64; then ask for the push.

## Results

- **Task 1.** The 652 examples of CommonMark and all 28,946 files of the trial (its 19,630 were without copies) give its
  trees. In each, and in 3 million random mixtures of the examples, every place lies inside its parent and after its
  sibling, and between blocks is nothing but blanks and the `>` of quotes. 10 MB with 490,680 **Nodes** take 68 to 88 ms
  (native).
  - A text in a quote or an item is shown without the `>` and the indentation of its lines. Each shown line is the end of
    its line in the file, so an edit can find what to put back.
  - The empty line at the end of a code block is not part of its text.
  - A row with fewer cells than its table has only the cells that are written.
  - The size of the wasm moved to task 2: before it, nothing calls the parser, so the build leaves it out.
- **Task 2.** 120,000 random sequences of edits and of typing, each step compared with a new load, then undone and redone;
  the last ones without a finding. On 2,203 of the owner's files up to 150 KB, 4,107 random edits were made and undone,
  and 22,329 refused.
  - They found more places of the package that are not exact: a list that goes on over a link definition after it, and a
    second definition in an item. Both are put right.
  - The wasm grows by 320 KB, from 1,179 KB to 1,498 KB; compressed by 90 KB (Brotli), from 258 KB to 348 KB. The trial
    had 74 KB, without the edits.
  - In 10 MB an edit takes 5 ms, 14 ms with the new view. Changing a link definition takes 130 ms, and an edit in one list
    that fills the file 233 ms: the cases named under Risks. The owner decides about them in task 8.
  - As the answer to question 4 says, no **Attribute** can be added. So a code block without a language cannot get one,
    nor a link a title, but in the text. To ask the owner with the pictures of task 5.
- **Task 3.** Every action writes a few blocks in place of a row of blocks beside each other (`replace_blocks` in
  `session/markdown_nodes.rs`, which decides about blank lines, `>` and indentation). `restructure` in `edit/markdown.rs`
  compares what comes out with the tree that was wanted, and refuses it when they differ.
  - 100,000 random sequences of edits and 30,000 of typing, each step compared with a new load, then undone and redone.
    On 2,203 of the owner's files, 23,207 random edits were made and undone, and 60,472 refused.
  - They found one move that crashed: the only text of a code block without a closing fence, to right after that block.
    What goes and what comes wanted the same lines. It is refused, with a test.
  - In 10 MB an action takes 5 to 6 ms, 14 ms with the view; in one list that fills the file up to 245 ms, 261 ms with
    the view. For task 8, as above.
  - Deleting the only content of a paragraph, a list or a mark deletes that **Element** too, as nothing can be written
    for an empty one. Without any block left the **Raw pane** shows.
  - An ordered list keeps its first number, and items that move leave their numbers in place. Items after an inserted one
    are not numbered again; Markdown counts them itself.
- **Task 4.** The owner's files give the numbers of the trial: 43 with a heading that skips a level (120 headings), 2 with
  a link to a missing anchor. Of all 19,630 it is 678 and 145; the trial had 676 and 145. The fixes, one after another, leave
  no skipped level in any of them. A check of 10 MB takes 6 ms.
  - Names are compared without case and without signs beyond ASCII that are no letters: GitHub keeps an unseen part of
    some emoji in the anchor, which nobody writes.
  - The marks that can close a heading, as in `### a ###`, stay as they are.
- **Task 5.** Approved by the owner 2026-12-25. Drawn: `design/system/pages/14-markdown.tsx`, on a wide window, on a phone
  and in the terminal, each beside the rows as they are now. The owner also changed the answer to
  question 4: `info` can be added to a code block without one, and `title` to a link. Nothing else can be added.
- **Task 6.** The core gives a closed row of Markdown its `preview`, up to 200 letters. Tried by hand in `tmux`: opening, the
  Lint fix, `info` for a code block, moving, the text and back, saving and undoing to the same bytes.
  - `a` on a block at the top proposed "inside" it, as for the root of XML; Markdown refuses that nearly always. It now
    proposes "after". `Tab` still changes it.
- **Task 7.** Opening by button, by drop and from the file manager; the rows as drawn; an insert goes after a block here too.
  The tests in Chrome and Firefox open, fix, insert, add `info`, save and undo to the same bytes.
- **Task 8.** `deno task speed` with 10 MB of Markdown, medians in Chrome and Firefox: opening 392 and 370 ms, most actions 19
  to 33 ms, a check 40 ms. XML and HTML are as fast as before.
  - The check itself took 75 ms (native) in a file with 138,000 headings, and now takes 43.
  - Above 50 ms, for the owner to decide: a **Lint fix**, 66 and 68 ms, as it checks the whole file and edits it; changing a
    link definition, about 130 ms (native), as it can change links anywhere; an edit in one list that fills the file, about
    240 ms (native), as the whole list is parsed again.
  - The owner accepted these three times above 50 ms on 2026-12-26.
  - The wasm is 1,608 KB now, 376 KB with Brotli; before Markdown 1,179 and 258 KB.

## Risks

- **Quotes and lists.** Their lines begin with `>` or spaces that belong to the quote or the list, not to the text
  inside. A text over several lines in one of them, in 23,744 and 25,361 places of the owner's files, has these marks
  between its lines. An edit must keep them. This is the hardest part, and the random tests have to cover it.
- **Edits that reach far.** Changing a link definition can change links anywhere, so the whole file is parsed: with 10 MB
  that can take longer than 50 ms. The same goes for one list that fills the file. What is above 50 ms is shown to the
  owner with its time.
- **Other readers differ.** 36 of the 2,273 files have another tree in the second parser, for example where a `~` in
  `25~50` begins a strikethrough. That changes only what the tree shows, never the file.
- **XML and HTML must not change.** All their tests stay as they are, and `deno task speed` must not get slower.
