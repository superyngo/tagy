# Document tree and editing session
Status: Draft

The first spec (BACKLOG O1). It covers the **Document tree** model (**Element** and **Leaf node**
variants), **Wrap**, **Comments** and **Remark**, **Declarations**, whitespace, **Node** identity,
row layout, **Front matter**, the **Raw pane** with two-way mapping, the **Breadcrumb**, and
**Repair** of files that do not parse, all behind one test seam: the core **Session**. The
**Format**/**Lint** spec (O2) and the **Validate** spec (O3) build on this one. Decisions come
from `docs/memo/2026-11-27-brainstorm.md` and BACKLOG W1–W16; this spec restates them and does
not change them.

## Problem Statement

People who edit XML, its **Dialects** (SVG, RSS/Atom, plist, …), HTML, and Markdown either use a
text editor, which shows no structure, or a structure tool that rewrites the file: it reorders
attributes, reflows whitespace, or normalizes the markup, so a small edit produces a whole-file
diff. Each format also has its own tool with its own model. There is no single editor that shows
any of these files as one navigable tree, lets the user change it through tree operations, and
writes back exactly what was there except for what the user changed. confy does this for
key–value config files; markup has no equivalent.

## Solution

tagy parses a file in its **Source format** into a **Document tree** where only an **Element**
has children; every other **Node** is a **Leaf node**: a **Text node** (optionally **CDATA**), a
**Comment**, or a **Declaration**. The user browses the tree as rows, selects a row to edit
it in a **Detail panel**, and changes the document through tree operations, including **Wrap**
and **Unwrap**. Saving writes the original source text back byte-for-byte except where the user
made an edit; whitespace the user never touched is never rewritten. A **Raw pane** shows and edits
the same document as text, mapped both ways to the tree, and a **Breadcrumb** shows where the
selection sits. An XML-family file that does not parse gets a **Repair** proposal to confirm, or
opens as text to fix by hand. The same core runs in the
terminal (TUI), the browser (web), and the desktop and mobile app (Tauri), so every host behaves
the same.

## User Stories

### Opening and saving

1. As an editor user, I want to open an XML file as a tree, so that I can see its structure at a glance.
2. As an editor user, I want to open an HTML file as the same kind of tree, so that I don't need a separate tool for HTML.
3. As an editor user, I want to open a Markdown file as the same kind of tree, so that headings, lists, and paragraphs become navigable nodes.
4. As an editor user, I want Markdown nodes named with the **CommonMark XML** vocabulary (`heading`, `paragraph`, `list`, …), so that the names are standard and predictable.
5. As an editor user, I want the **Dialect** of an XML file detected by its extension, so that an `.svg` file is treated as SVG without asking me.
6. As an editor user, I want a `.xml` file whose extension is ambiguous to be identified by its root element and namespace, so that an RSS feed and a Maven `pom.xml` are told apart.
7. As an editor user, I want saving a file I did not change to produce exactly the bytes I opened, so that opening a file in tagy is never a risk.
8. As an editor user, I want saving after an edit to change only the bytes of the nodes I edited, so that my diff shows only my change.
9. As an editor user who shares files with others, I want their indentation, line endings, quoting, and attribute order preserved, so that I don't create noise in their history.
10. As an XML user, I want a file that is not well-formed to show me each error (line, column, reason) and the proposed **Repair** with every change highlighted before anything loads, so that nothing is fixed behind my back.
11. As an XML user, I want to accept the **Repair** and get the tree, with the file on disk unchanged until I save, so that I decide when the fix is written.
12. As an XML user, I want to decline the **Repair** and get the file in **Raw write** with the errors marked, so that I can fix it by hand without leaving tagy.

### Node kinds

13. As an editor user, I want every item in the tree to be either an **Element**, the only kind with children, or a **Leaf node**, so that the model is simple to learn.
14. As an editor user, I want an **Element** row to show its tag name and **Attributes**, so that I can identify it without opening it.
15. As an editor user, I want a **Text node** row to show its text, so that I can read content in the tree.
16. As an editor user, I want `<b class="x">world</b>` to appear as a `b` **Element** containing one **Text node**, so that text never secretly carries attributes.
17. As an editor user, I want `<span>a<b>b</b>c</span>` to appear as a `span` with three children in order, so that **Mixed content** keeps its true order.
18. As an editor user, I want a **Text node** to have no children and no **Attributes**, so that the only way to structure text is explicit.
19. As an XML user, I want a **CDATA** section shown as a **Text node** with a CDATA marker, so that I read and edit it like any text.
20. As an XML user, I want the CDATA shell kept on save, so that my `<![CDATA[ ]]>` source is unchanged.
21. As an XML user, I want an edit that puts `]]>` inside **CDATA** refused with a reason, so that a save is always well-formed.

### Comments

22. As an editor user, I want each **Comment** shown as a row at its position among its siblings, so that I see comments where they are in the file.
23. As an editor user, I want to edit a **Comment**'s text, so that I can keep notes current.
24. As an editor user, I want to insert and delete a **Comment**, so that I can annotate the document.
25. As an editor user, I want to show or hide all **Comments** with one toggle, so that I can focus on structure when I need to.
26. As an editor user, I want to **Remark** a **Node** (turn it into a **Comment**), so that I can disable markup without deleting it.
27. As an editor user, I want to un-**Remark** a **Comment** whose text parses as markup in its place, so that I can re-enable disabled markup.
28. As an editor user, I want a **Remark** or un-**Remark** that would produce invalid markup refused with a reason, so that the document never breaks.
29. As an editor user, I want a **Comment** directly above a **Node** to go with that **Node** when I delete it, so that its explanation doesn't become orphaned.
30. As an editor user, I want a **Trailing comment** on the same line after a **Node** shown in the **Detail panel**, so that it stays attached without taking a row.

### Declarations

31. As an XML user, I want the XML declaration, processing instructions, and the doctype shown as **Declaration** rows, so that everything in the file has a place in the tree.
32. As an HTML user, I want `<!DOCTYPE html>` shown as a **Declaration** row, so that I see the document mode.
33. As an editor user, I want to edit a **Declaration**'s raw text, so that I can change it without leaving tagy.
34. As an editor user, I want **Format** and **Lint** never to touch a **Declaration** body, so that tagy doesn't reformat text it doesn't understand.
35. As an editor user, I want tagy later to offer an editor and formatter matched to a **Declaration**'s body language (e.g. YAML **Front matter**), so that metadata gets proper tooling.

### Wrap and Unwrap

36. As an editor user, I want to **Wrap** a selected **Text node** in a new **Element** by command, so that I can give text a tag.
37. As an editor user, I want to **Wrap** several adjacent sibling **Nodes** in one new **Element**, so that I can group them.
38. As an editor user, I want adding an **Attribute** to a **Text node** to **Wrap** it automatically, so that I don't have to wrap first and then add the attribute.
39. As an editor user of HTML, I want an automatic **Wrap** to pre-fill the tag `span`, so that the common case needs no typing.
40. As an editor user of generic XML, I want an automatic **Wrap** to leave the tag empty for me to fill, so that tagy never invents a tag my schema doesn't know.
41. As an editor user of an XML **Dialect**, I want the **Dialect** to be able to supply its own default wrap tag, so that the default fits the vocabulary.
42. As an editor user, I want to change the pre-filled wrap tag before or after the **Wrap**, so that the default is only a suggestion.
43. As an editor user of Markdown, I want actions that would need an automatic **Wrap** to be refused, so that I don't create markup Markdown cannot express.
44. As an editor user, I want to **Unwrap** an **Element**, removing it and keeping its children in place, so that I can undo a wrap or strip a tag.

### Editing

45. As an editor user, I want to edit a **Text node**'s text, so that I can change content.
46. As an editor user, I want to rename an **Element**'s tag, so that I can change its meaning.
47. As an editor user, I want to add, edit, rename, and remove **Attributes** in a key-value table in the **Detail panel**, so that attribute editing feels like confy.
48. As an editor user, I want to insert a new **Node** before, after, or inside a selected **Node** by typing its markup into a field prefilled with a template for the **Source format**, so that I can extend the document in any format with one familiar step.
49. As an editor user, I want a newly inserted **Node** to copy its siblings' indentation, so that the file still looks hand-written.
50. As an editor user, I want to delete a **Node** and its subtree, so that I can remove content.
51. As an editor user, I want an edit that would make the document invalid for its **Source format** to be refused with a message, leaving the document unchanged, so that I never save broken markup.

### Undo, move, copy and paste, search

52. As an editor user, I want to undo and redo every edit, including a **Raw write** Apply and an accepted **Repair**, so that no change is a risk.
53. As an editor user, I want undo to bring back the same selection and collapse state, so that I land where I was.
54. As an editor user, I want to move a **Node** up or down among its siblings, so that I can reorder content.
55. As an editor user, I want to move a **Node** into another parent, so that I can restructure the document.
56. As an editor user, I want a moved **Node** to keep its leading comments and **Trailing comment** and fit its new siblings' indentation, so that the file still reads well.
57. As an editor user, I want to copy or cut a **Node** (or adjacent siblings) as markup text, so that I can reuse it here or in another app.
58. As an editor user, I want to paste markup text before, after, or inside a **Node**, refused with a reason when it does not parse there, so that pasting never breaks the document.
59. As an editor user, I want to search tags, **Attribute** names and values, and text, stepping through the matches, so that I can find things in a large document.
60. As an editor user, I want to filter the tree to matching **Nodes** and their ancestors, so that I can focus on what I'm looking for.

### Raw pane and Breadcrumb

61. As an editor user, I want to switch between the tree and a **Raw view** of the whole document at any time, so that I can see the markup itself.
62. As an editor user, I want to edit the whole document as text in **Raw write**, then Apply or Cancel, so that I can make edits the tree has no operation for.
63. As an editor user, I want an Apply whose text does not parse to show the errors and a **Repair** proposal, letting me accept it or keep editing, so that a bad buffer never replaces a good document.
64. As an editor user, I want selecting a **Node** in the tree to select its source in the **Raw pane**, so that I see exactly which text it is.
65. As an editor user, I want moving the caret in the **Raw pane** to reveal and select the **Node** it sits in, so that I can find text in the tree.
66. As an editor user, I want a **Breadcrumb** showing the path from the root to the selected **Node**, live in the tree and the **Raw pane**, so that I always know where I am.
67. As an editor user, I want to pick a **Breadcrumb** segment to select that ancestor, so that I can climb the tree in one step.

### Whitespace

68. As an editor user, I want whitespace-only **Text nodes** that contain a line break (indentation) hidden from the tree, so that the tree is not cluttered with layout.
69. As an editor user, I want whitespace on one line, such as the space in `<b>a</b> <i>b</i>`, shown as content, so that I can see and edit spaces that affect rendering.
70. As an editor user, I want all whitespace shown inside `<pre>` and inside `xml:space="preserve"`, so that I can see every character where whitespace is meaningful.
71. As an editor user, I want hidden whitespace still kept and written back unchanged, so that hiding is only a view.
72. As an XML user, I want a whitespace-only **CDATA** section always shown, so that I can see, select, and delete a section the author wrote on purpose.
73. As an editor user, I want **Trailing whitespace** kept as it is unless I edit that text or run **Format**, so that tagy never makes invisible changes.
74. As an editor user, I want a show-whitespace toggle in the **Raw pane** and **Detail panel** text fields, so that I can see **Trailing whitespace** when it matters.
75. As an editor user, I want inserts, moves, and pastes never to add **Trailing whitespace**, so that tagy's own output is clean.
76. As an editor user, I want a **Node**'s **Trailing blank lines** to go with it when I delete, move, or cut it, so that the spacing between the remaining **Nodes** stays as it was.
77. As a Markdown user, I want every edit to keep at least one blank line between blocks that need one, so that tagy never merges two paragraphs.
78. As an editor user, I want the **Detail panel** to show how many **Trailing blank lines** follow the selected **Node**, so that I can see spacing the tree hides.

### Node identity and collapse

79. As an editor user, I want my selection to stay on the same **Node** after an edit elsewhere, so that the cursor doesn't jump.
80. As an editor user, I want a collapsed **Node** to stay collapsed after unrelated edits, so that my view is stable while I work.
81. As an editor user, I want **Mixed content** collapsed into one row by default and element-only children expanded, so that prose reads as prose and structure reads as structure.
82. As an editor user, I want to toggle any **Node** between collapsed and expanded, so that I can override the default.
83. As an editor user, I want collapse state to reset to the default when I reopen a file, so that tagy keeps no hidden per-file state.

### Value types

84. As an editor user, I want every value kept exactly as written (`1.0` stays `1.0`, `yes` stays `yes`), so that tagy never rewrites my data by guessing types.
85. As an editor user, I want tagy later to offer type-aware inputs (dropdown for an enumeration, checkbox for a boolean, swatch for a color) when a schema or **Dialect** knows an **Attribute**'s **Value type**, so that I enter valid values faster.

### Row layout and Detail panel

86. As an editor user, I want an **Element** row to show the tag and **Attributes** on one line, truncated when long, so that rows stay one line high.
87. As an editor user, I want selecting a row to open the **Detail panel** with the full **Attributes** as a key-value table, so that I can see what was truncated and edit it.
88. As an editor user, I want the same rows and **Detail panel** content in the TUI, web, and app, so that switching hosts doesn't change what I see.

### Front matter

89. As a Markdown user, I want `---` YAML or `+++` TOML **Front matter** shown as one **Declaration** of kind `front_matter` with body language YAML or TOML, so that it has a place in the tree.
90. As a Markdown user, I want the **Front matter** body kept as raw text and written back unchanged, so that tagy never reformats my metadata.
91. As a Markdown user, I want to edit the raw **Front matter** text, so that I can change metadata before the key-value editor exists (W10).

### Large files

92. As an editor user, I want a 10 MB XML file to open in about a second and each edit to show at once, so that big files feel like small ones.
93. As an editor user, I want a warning before opening a very large file, so that I know it may be slow and can back out.

### Hosts

94. As a terminal user, I want the same tree and edits in the TUI, so that I can work over SSH.
95. As a browser user, I want the same tree and edits on the web with no install, so that I can edit a file anywhere.
96. As a desktop or mobile user, I want the same tree and edits in the app, with native open and save, so that tagy works like a normal app.
97. As a maintainer, I want all hosts driven by one **Session** in the core, so that a behavior fixed once is fixed everywhere.

## Implementation Decisions

### Architecture (W11)

- `tagy-core` is pure Rust and owns parsing, the **Document tree**, lossless editing, and all
  editor state. It does no file I/O, has no C dependency, and must build for
  `wasm32-unknown-unknown`. Every core dependency must meet the same bar.
- Hosts: `tagy-tui` (ratatui, calls the core natively), `tagy-ffi` (wasm-bindgen wrapper),
  `web/` (TypeScript UI over the wasm core), `tagy-tauri` (Tauri shell over the web UI for desktop
  and mobile; adds native file I/O only, editing runs in the in-webview wasm core). Same split as
  confy.
- Hosts read files and hand the core text plus a file name; the core never opens files.

### Edit pipeline

- The source text is the only document state; the **Document tree** is parsed from it. Every
  **Intent** that changes the document runs the **Edit pipeline**:
  1. Translate the **Intent** into one or more text replacements on the source, plus the tree the
     edit should produce, with **Node** IDs already assigned (the expected tree).
  2. Reparse only the smallest **Element** that encloses the replacements; reparse the whole
     document when that region does not parse on its own.
  3. Compare the result with the expected tree. Match: commit, taking IDs from the expected tree.
     Parse failure or mismatch: refuse with the reason and leave the document unchanged.
- Every refusal in this spec is this one check, not a separate mechanism: `]]>` in CDATA, `--` or
  a nested comment in a **Remark**, a paste or un-**Remark** that does not parse, a move the
  target does not allow, Markdown blocks that would merge, and any edit invalid for the
  **Source format**.
- Apply in **Raw write** and an accepted **Repair** have no expected tree: **Nodes** whose source
  text is unchanged keep their IDs, the rest get new IDs (see Raw pane).
- An undo step stores the replaced text and the IDs its **Nodes** had; undo applies the inverse
  replacement and restores those IDs. Redo replays the forward step.
- Source: confy's block-edit design
  (`~/repos/confy/docs/spec/2026-09-15-block-edit-whole-file-reparse-design.md`), where routing
  every edit through text and reparse cut code and sped edits up.
- The 50 ms **Intent** target (Performance) depends on the partial reparse; the O4 spike measures
  it.

### The Session seam

- One **Session** per open document. It is the only interface hosts use and the only seam tests
  use.
- Operations, in prose:
  - Load: text and file name in → a **Session**. The file name drives **Source format** and
    **Dialect detection**. An XML-family file that is not well-formed yields a **Repair**
    proposal instead (see Files that do not parse).
  - Dispatch: one **Intent** in → the **Session** state after it, or a refusal with a reason
    and the document unchanged. Every **Intent** is atomic.
  - Snapshot: the **View rows** in the range the host asks for (its visible window) plus the
    total row count, the selection, **Detail panel** content, **Breadcrumb**, and **Raw pane**
    state (mode, text, selected span, error marks); this is everything a host draws.
  - Serialize: the document's current source text, which the host writes to disk.
- The **Intent** and **Snapshot** shapes are the wire contract to the wasm layer; they must be
  serializable (as confy's `Intent`/`SessionSnapshot` are through serde-wasm-bindgen).
- First-wave **Intents**: select **Node**; toggle collapse; edit text; rename tag; add, edit,
  rename, remove **Attribute**; insert **Node** (before, after, inside); delete **Node**; **Wrap**
  (one **Node** or adjacent siblings, with a tag); **Unwrap**; edit **Comment** text; insert
  **Comment**; **Remark** and un-**Remark**; edit **Declaration** body; toggle show/hide
  **Comments**; switch Tree, **Raw view**, **Raw write**; edit the **Document buffer**; Apply;
  Cancel; move the **Raw pane** caret; accept or decline a **Repair**; undo; redo; move **Node**
  (up, down, into another parent); copy; cut; paste (before, after, inside); search, next and
  previous match; toggle filter.

### Document tree

- Only an **Element** (tag, ordered **Attributes**, ordered children) has children. Every other
  **Node** is a **Leaf node**: no tag, no **Attributes**, no children. Variants:
  - **Text node**: character data. A **CDATA** section is a **Text node** with a CDATA flag.
  - **Comment**: the text inside `<!-- -->` (also HTML comments in Markdown).
  - **Declaration**: a kind label plus raw text.
- Markdown **Nodes** use **CommonMark XML** names.
- Every **Leaf node** sits at its source position among its parent's children; the parent is the
  **Element** that lexically encloses it, so there is no level guessing (unlike confy's
  line-based comments).

### CDATA

- Shown as a **Text node** row with a CDATA marker; edited as plain text; **Wrap** and **Unwrap**
  work as for any **Text node**.
- Written back inside its original `<![CDATA[ ]]>` shell.
- An edit whose text contains `]]>` (the CDATA end marker) is refused with a reason, like any
  invalid edit. tagy does not split the section or drop the shell; this keeps the round trip
  lossless and the model to one row per section.

### Raw pane and two-way mapping

- After confy: the **Raw pane** shows the whole document as text in two states. **Raw view** is
  read-only and shows Serialize output. **Raw write** edits a **Document buffer**: Apply parses the
  whole buffer and, on success, replaces the document as one atomic **Intent**; Cancel discards
  the buffer. The **Session** stays the only source of truth; the pane is a view of it.
- Raw pane mode and the **Document buffer** live in the **Session**, so every host behaves the
  same.
- Apply replaces the document: **Nodes** whose source text is unchanged keep their IDs where the
  parser can match them; the rest get new IDs. Selection and collapse follow surviving IDs.
- Two-way mapping, both in the first wave:
  - Tree → text: selecting a **Node** selects its source span in the **Raw pane**.
  - Text → tree: moving the caret selects the innermost **Node** whose span contains it, expanding
    collapsed ancestors so its row is visible.
  - In **Raw write**, text → tree works while the **Document buffer** equals the document. Once the
    buffer has unapplied changes no tree matches it, so caret mapping pauses until Apply or Cancel.

### Breadcrumb

- The **Breadcrumb** shows the tags from the root to the selected **Node**; a **Leaf node** ends
  it with its kind (text, comment, or the **Declaration** kind).
- Picking a segment selects that ancestor. It stays live in Tree, **Raw view**, and **Raw write**,
  and follows the text → tree mapping.

### Files that do not parse (Repair)

- HTML and Markdown always load (their parsers accept any input; see Lossless round trip). This
  section covers the XML family: XML, its **Dialects**, and XHTML.
- When strict parsing fails, the core runs a lenient parse and returns a **Repair** proposal:
  every error (line, column, reason) and the proposed text changes as a diff. Nothing loads until
  the user decides.
  - Accept: the repaired text loads as the document. It now differs from the file on disk, so the
    document is unsaved; the file changes only when the user saves.
  - Decline: the **Session** opens in **Raw write** with the original text as the **Document
    buffer**, errors marked, and no tree. The tree appears after an Apply that parses.
- An Apply in **Raw write** whose buffer does not parse gets the same **Repair** proposal. Accept
  applies the repaired text; decline keeps the user in **Raw write** with the errors marked.
- A **Repair** is the only path where tagy proposes changes the user did not type, and it always
  needs confirmation. The lossless round trip guarantee applies to input that parses.

### Comments and Remark

- A **Comment** is a row, drawn dimmed. A **Session**-level toggle shows or hides all
  **Comments**; like collapse, it is a view state only.
- Attachment (after confy): a **Comment** directly above a **Node** with no blank line between is
  that **Node**'s leading comment and is deleted with it. A comment on the same line after a
  **Node** is a **Trailing comment**: not a **Node** or row, shown in the **Detail panel**, and
  kept with its **Node**.
- Moving a **Node** moves its leading comments and its **Trailing comment** with it.
- **Remark** turns one **Node** (or adjacent siblings) into one **Comment** holding their source
  text. Refused when that text contains `--` (not allowed inside an XML comment) or a nested
  comment (HTML would end the comment early at the inner `-->`).
- Un-**Remark** parses the **Comment** text as a fragment in its parent's context. It replaces the
  **Comment** with the parsed **Nodes** only when parsing succeeds; otherwise it is refused with
  the parser's reason and the **Comment** stays.

### Declarations and their extension point

- **Declaration** kinds in the first wave: XML declaration (`<?xml …?>`), processing instruction
  (any position, labelled with its target), doctype (XML, including an internal DTD subset;
  HTML), and Markdown **Front matter**. Candidate: Markdown link reference definitions, which
  CommonMark XML drops.
- Every **Declaration** carries a kind and a body language (e.g. `yaml`, `toml`, `dtd`, PI
  pseudo-attributes, or none). The first wave edits the body as raw text only and writes it back
  unchanged unless edited; **Format** and **Lint** skip it.
- Extension point: the core picks a body editor and a body formatter by body language through an
  extensible layer (the same pattern as **Dialects**), with raw text as the fallback. Later
  examples: confy's key-value editor and formatting for YAML or TOML **Front matter** (W10), PI
  pseudo-attributes as a key-value table, DTD-aware editing. Adding one must not change the
  **Document tree** model or the **Intent** set beyond new body-edit **Intents**.

### Performance

- Targets, measured on a 10 MB XML file: load within 1 s native and 3 s in the web host; a single
  **Intent** to updated **Snapshot** within 50 ms. These are starting points; benchmarks set the
  final numbers and run in CI to catch regressions.
- Windowed **Snapshot**: the host sends the visible row range and gets only those **View rows**
  plus the total count, so a document with 100,000 rows still sends tens of rows across the wasm
  boundary per update.
- Undo history stores each step's change, not a copy of the whole document.
- Live **Lint** and **Validate** on large documents (incremental or deferred) are decided in O2
  and O3.
- Above a size threshold (50 MB to start) the host warns before loading; the user can continue.
  Streaming or partial loading is not in the first wave (W15).

### Undo and redo

- The **Session** keeps a history of every **Intent** that changed the document, including Apply
  and an accepted **Repair**. View-only **Intents** (select, collapse, show or hide **Comments**,
  search, filter, Raw pane mode) are not in the history.
- Undo restores the previous document exactly, including the **Node** IDs it had, so selection
  and collapse come back with it. Redo replays the undone step. A new edit after an undo clears
  the redo steps.
- The history lasts for the **Session** and is not saved.

### Move, copy, and paste

- Move up or down swaps a **Node** with its neighbouring sibling, skipping hidden whitespace.
  Move into another parent places it before, after, or inside a target **Node**. A move keeps the
  **Node**'s ID and its subtree's IDs, and is refused when the result would be invalid for the
  **Source format** (same rule as every edit).
- A moved **Node** takes the indentation of its new siblings, as an inserted **Node** does; lines
  inside it shift by the same amount, except blank lines, which stay empty. Inside `<pre>` and `xml:space="preserve"` nothing is
  re-indented.
- Copy returns the selected **Node** (or adjacent siblings) as its source text; the host puts it
  on the clipboard. Cut is copy plus delete. The core never touches the clipboard itself.
- Paste parses the text as a fragment in the target parent's context, the same as un-**Remark**.
  On success the new **Nodes** get new IDs and the first line takes the insert indentation; on
  failure the paste is refused with the parser's reason. Text copied from other apps pastes the
  same way.
- Insert is paste of typed text: the host opens a field prefilled with a template for the
  **Source format** (XML and HTML: `<tag></tag>`; Markdown: an empty paragraph), and the user
  edits it. The text then goes through paste unchanged, so insert, paste, and un-**Remark** share
  one path and Markdown needs no per-kind syntax generation. There is no form-based insert by
  **Node** kind.

### Search and filter

- Search matches tag names, **Attribute** names and values, and the text of every **Leaf node**,
  as plain text, case-insensitive by default. Matches are listed in document order; next and
  previous select a match and expand its collapsed ancestors.
- Filter shows only matching **Nodes** and their ancestors; clearing it restores the tree. Search
  and filter are view state and never change the document.

### Lossless round trip

- Load then serialize with no **Intent** returns the input byte-for-byte, for every
  **Source format** and every input the parser accepts.
- After an **Intent**, only the source span of the affected **Nodes** changes; all other bytes,
  including whitespace-only **Text nodes**, quoting, attribute order, and line endings, are
  unchanged.
- Whitespace is never rewritten on save. Rewriting indentation is **Format** (O2), which runs only
  on user command.
- HTML input the parser had to repair (unclosed or misplaced tags) still loads; where the repaired
  tree cannot be serialized back to the original bytes, the place is reported by **Lint** (O2).

### Wrap and Unwrap (W6)

- **Wrap** inserts one new **Element** around one **Node** or a run of adjacent siblings;
  **Unwrap** removes an **Element** and splices its children into its parent at its position.
- **Wrap** runs on an explicit **Intent**, or automatically when an **Intent** needs an
  **Element** but targets a **Text node** (first wave: adding an **Attribute**).
- Automatic wrap tag: HTML `span`; generic XML empty (the user must fill it before the edit
  commits); a **Dialect** may supply its own default. The tag is always editable.
- Markdown refuses any **Intent** that would need an automatic **Wrap**.

### Whitespace (W7)

- Whitespace-only **Text nodes** stay in the model.
- A whitespace-only **Text node** that contains a line break produces no **View row**. One without
  a line break is content and produces a row.
- Inside `<pre>` and inside an **Element** with `xml:space="preserve"` (inherited by
  descendants), every whitespace-only **Text node** produces a row.
- A **Text node** with the **CDATA** flag always produces a row, even when it holds only
  whitespace with a line break: a CDATA section is written on purpose, never layout.
- An inserted **Node** takes the indentation of its preceding sibling, or of its following sibling
  when it is first; under an empty parent, the parent's indentation plus the unit inferred from
  the file.

### Trailing whitespace and Trailing blank lines

- **Trailing whitespace** (spaces and tabs before a line break) is kept byte-for-byte; only an
  edit to that text or **Format** can change it. Its meaning differs by **Source format**: a
  Markdown hard line break (two or more spaces), XML character data, HTML collapsible space.
- A show-whitespace toggle in the **Raw pane** and in **Detail panel** text fields draws line-end
  spaces as `·` and tabs as `→`. It is view state, off by default; tree rows do not mark it.
- tagy never creates **Trailing whitespace**: inserted, moved, and pasted **Nodes** leave blank
  lines empty instead of indenting them.
- **Trailing blank lines** (after confy's Block): the run of blank lines right after a **Node**
  belongs to it. Delete, move, and cut take them with the **Node**; copy and **Remark** do not
  include them. They already exist as whitespace-only **Text nodes** (W7), so nothing new is
  stored.
- In Markdown, blank lines are syntax. After any **Intent**, blocks that need a blank line between
  them keep at least one, so paragraphs and lists never merge.
- The **Detail panel** shows a read-only "Blank after" count for the selected **Node**.
- **Format** strips **Trailing whitespace** except Markdown hard line breaks and inside `<pre>`,
  `xml:space="preserve"`, **CDATA**, **Comments**, and **Declarations**; **Lint** reports it,
  fixed by **Format** rather than a one-click fix; whether **Format** limits runs of blank lines
  is decided in O2.

### Values and Value types

- The **Document tree** stores every **Attribute** value and every **Leaf node** text as its
  original string. The core never converts values to numbers, booleans, or dates; this is what
  keeps the round trip lossless.
- A **Value type** is optional information about a value, supplied by a loaded schema (XSD or DTD,
  O3) or by a **Dialect** (e.g. HTML boolean and enumerated attributes, SVG colors and lengths).
  It may drive type-aware inputs in the **Detail panel** and type hints alongside **Validate**; it
  never blocks an edit and never changes stored text.
- The first wave has no **Value types**: every value is edited as a string. Only the extension
  point is in scope: providers keyed by schema or **Dialect**, the same pattern as **Dialects**
  and the **Declaration** extension point.

### Node identity (W8)

- Each **Node** gets an internal ID at load. IDs are stable for the **Session**: an **Intent**
  never changes the ID of a **Node** it did not create or delete; **Wrap** and **Unwrap** keep the
  IDs of the wrapped children. **Remark** gives the new **Comment** a new ID; un-**Remark** gives
  the restored **Nodes** new IDs.
- IDs are not written to the file and not persisted across **Sessions**.
- Selection and collapse state are keyed by ID.

### View rows and collapse (W5 provisional, W8, W9)

- Each **View row** carries the **Node** ID, depth, kind, and display text. An **Element** row
  shows the tag and **Attributes** on one line; the host truncates to its width.
- Default collapse: an **Element** whose children include a non-whitespace **Text node** is
  collapsed into one row; an element-only **Element** is expanded. The user can toggle any
  **Node**; the toggle lasts for the **Session**. Collapse is a view state and never changes the
  document. This rule is provisional (W5) and may be retuned after hands-on use.
- The **Detail panel** for an **Element** lists its **Attributes** as an ordered key-value table;
  for a **Text node** or **Comment**, its full text; for a **Declaration**, its body (raw text in
  the first wave). An **Element**'s **Trailing comment** also shows there.

### Front matter

- A Markdown file that starts with a `---` or `+++` fenced block gets one **Declaration** of kind
  `front_matter` as the first child of `document`, with body language `yaml` or `toml` and the
  block body as raw text. **XML export** writes it as `<front_matter format="yaml">` (or `toml`).
- The fences and body are written back unchanged unless the user edits the body text.
- **Format** and **Lint** never touch it (O2). Key-value editing is later (W10), through the
  **Declaration** extension point.

### Dialects (W3)

- **Dialect detection**: file extension first; when the extension is ambiguous (e.g. `.xml`),
  root element name and namespace.
- In this spec a **Dialect** supplies only a default automatic wrap tag. The full extension point
  (e.g. SVG preview) is designed later.

## Testing Decisions

- A good test drives the **Session** only: load text, dispatch **Intents**, then assert on the
  **Snapshot** and the serialized text. Tests never reach into parser, tree, or span internals, so
  the internals can be replaced without touching tests.
- One seam: `tagy-core`'s **Session**. Hosts are thin renderers of the **Snapshot** and get no
  seam of their own in this spec.
- Test groups:
  - Round trip: fixture files per **Source format** and **Dialect** (including odd whitespace,
    CRLF, mixed quoting, **Front matter**, entities) load and serialize byte-for-byte.
  - Property-based round trip: generated documents survive load → serialize unchanged, and a
    random edit changes only the edited **Node**'s span.
  - **Intents**: each first-wave **Intent** on representative documents, asserting the serialized
    text and **View rows**; refused **Intents** leave serialize output identical.
  - **Wrap**/**Unwrap**: manual and automatic, default tags per **Source format**, Markdown
    refusal, IDs kept.
  - Whitespace visibility: line-break whitespace hidden, same-line spaces shown, `<pre>` and
    `xml:space="preserve"` (including inheritance) shown.
  - **Leaf node** variants: **CDATA** shell, **Comments**, and **Declarations** of every kind
    round-trip byte-for-byte and appear as the right rows.
  - **Remark**/un-**Remark**: round trip restores equivalent markup; refusals (`--`, nested
    comment, unparseable text) leave serialize output identical; leading-comment deletion.
  - **Raw pane**: Apply of edited text, Cancel, Apply of unparseable text (refused, **Repair**
    proposal), IDs kept for unchanged **Nodes** across Apply.
  - Two-way mapping and **Breadcrumb**: tree → span and caret → **Node** on nested, mixed-content,
    and **Leaf node** fixtures; mapping pauses on a dirty **Document buffer**.
  - **Repair**: a corpus of not-well-formed XML (unclosed tags, unquoted attributes, bad
    entities, stray `<`) yields errors with positions and a proposal that parses; accept loads,
    decline opens **Raw write** with no tree.
  - Identity: selection and collapse survive a sequence of unrelated **Intents**.
  - Undo and redo: undo after every kind of **Intent** (including Apply and **Repair**) restores
    serialize output and IDs; redo replays; a new edit clears redo.
  - Move, copy, paste: moves keep IDs and comments and re-indent; refused moves and unparseable
    pastes leave serialize output identical; copy then paste round-trips the source text.
  - Search and filter: matches across tag, **Attribute**, and **Leaf node** text; filter keeps
    ancestors; neither changes serialize output.
  - **Trailing whitespace** and **Trailing blank lines**: untouched on unrelated edits; inserts,
    moves, and pastes create none; delete, move, and cut carry the blank lines; Markdown edits
    never merge blocks.
  - Benchmarks: load, a single **Intent**, and a windowed **Snapshot** on 1 MB and 10 MB
    fixtures, tracked in CI against the performance targets.
  - wasm gate: `tagy-core` builds for `wasm32-unknown-unknown` in CI, and a check that the core
    has no file-system access.
- Prior art: confy's `confy-core` tests — `roundtrip.rs`, `roundtrip_proptest.rs`,
  `session_headless.rs`, `hostile_input.rs`, and `no_fs_gate.rs`.

## Out of Scope

- Conversion between **Source formats**; **XML export** gets its own spec (W1).
- **Format**, **Lint** (O2) and **Validate** (O3).
- Package formats: OOXML, EPUB, ODF (W2).
- HTML-like templates: Vue, Svelte, JSX, BBCode (W4).
- **Value types** and type-aware editing; only the extension point is in scope.
- Language-aware editing and formatting of **Declaration** bodies, including key-value editing
  of **Front matter** (W10); only the extension point is in scope.
- The **Dialect** extension point beyond a default wrap tag, including SVG preview (W3).
- Inline `<svg>` and MathML inside HTML (foreign content).
- Streaming or partial loading of very large files (W15).
- Persisting collapse state or any other per-file state across **Sessions**.

## Further Notes

Not decided by this spec; each needs a decision before or during implementation:

- Parsers (main technical risk; tentative plan, confirmed or replaced by the parser spike, O4):
  `rowan` as the shared lossless syntax tree, as in confy, with the **Document tree** as a view
  over it. XML (with **Dialects** and XHTML) and HTML: one hand-written lexer and parser into
  `rowan` with an XML profile (strict, plus lenient for the **Repair** proposal) and an HTML
  profile (case-insensitive names, void elements, raw-text `script` and `style`, optional end
  tags, unquoted attributes). Lenient XML and HTML need mostly the same recovery, so one parser
  gives one span mapping. Fallback, only if the HTML profile fails the spike's HTML corpus: the
  `html5gum` tokenizer (WHATWG, pure Rust, source spans) with tagy's own tree building, since
  `html5ever` gives no spans and moves nodes. Where tagy's tree differs from a browser's, **Lint**
  reports it. Markdown: `pulldown-cmark`'s offset iterator mapped to **CommonMark XML** names,
  with markers kept in the source text.
- Search options beyond plain case-insensitive text (regular expressions, search inside one
  field only).
