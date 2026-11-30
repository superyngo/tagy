# Format and Lint
Status: Approved

The second spec (BACKLOG O2). It covers **Format** (rewriting layout on command) and **Lint**
(reporting style problems, with a few **Lint fixes**), and how their **Problems** are shown. It
builds on the O1 spec (`docs/spec/2026-11-27-document-tree.md`): both run inside the core
**Session**, and every change they make goes through the **Edit pipeline**. **Validate** (O3)
shares the **Problem** presentation defined here. Decisions come from
`docs/memo/2026-11-27-brainstorm.md` (sections "格式化與 lint", "O2 銜接"); this spec restates
them and does not change them.

## Problem Statement

O1 makes tagy write back exactly what was there, so it never fixes messy layout on its own. Users
still need two things a lossless editor does not give them: a way to clean up indentation when
they choose to, and a way to see style problems (inconsistent indentation, duplicate IDs, broken
in-document links) without tagy changing anything behind their back. Both must stay safe: cleaning
layout must never change content, and checking must never block editing or saving.

## Solution

**Format** runs only when the user asks, on the whole document or a selected subtree. It changes
only whitespace, as one **Intent** through the **Edit pipeline**, so the resulting tree differs
from the original only in whitespace, every **Node** keeps its ID, and undo restores it. Its style
is a fixed default per **Dialect**, overridden only by `.editorconfig` indentation and line
endings. Whitespace-significant content is never touched.

**Lint** never changes the document. It runs on open and after each committed edit, reports
**Problems** as markers on tree rows and in a **Problems list**, and never blocks anything. Four
rules offer a one-click **Lint fix**, which is an ordinary undoable **Intent**. **Format** and
**Lint fixes** stay separate features: **Format** changes only whitespace and can safely run on a
whole document; a **Lint fix** may change content and is applied one **Problem** at a time.

## User Stories

### Format

1. As an editor user, I want to **Format** the whole document on command, so that I can clean up messy indentation when I choose to.
2. As an editor user, I want to **Format** only the selected subtree, so that my diff stays limited to the part I am working on.
3. As an editor user, I want **Format** never to run on its own (not on save, not on open), so that opening and saving a file stay byte-for-byte safe.
4. As an editor user, I want **Format** to change only whitespace, so that I can run it on a whole document without checking its content afterwards.
5. As an editor user, I want to undo a **Format** in one step, so that a result I don't like costs nothing.
6. As an editor user, I want my selection and collapsed rows to survive a **Format**, so that I don't lose my place.
7. As an editor user, I want **Format** to indent with my project's `.editorconfig` indentation and line ending, so that the result matches the rest of the project.
8. As an editor user without an `.editorconfig`, I want a sensible fixed default per **Dialect**, so that **Format** works without setup.
9. As an editor user, I want an **Element** whose children are all **Elements** to get one child per line, re-indented, so that structure reads at a glance.
10. As an HTML user, I want **Mixed content** left exactly as it is, so that **Format** never adds visible spaces to my text.
11. As an HTML user, I want `<pre>`, `<textarea>`, `<script>`, and `<style>` left untouched, so that **Format** never changes what the page shows or runs.
12. As an XML user, I want `xml:space="preserve"` subtrees and **CDATA** left untouched, so that **Format** respects the document's own whitespace rules.
13. As an editor user, I want long attribute lists left on one line, so that **Format** never reflows my attributes.
14. As a Markdown user, I want **Format** unavailable for Markdown in the first wave, so that indentation that carries meaning is never rewritten.
15. As an editor user, I want **Format** to remove **Trailing whitespace** outside untouched content, so that the formatted part is clean.

### Lint

16. As an editor user, I want **Lint** to run when I open a file and after each committed edit, so that problems show up without my asking.
17. As an editor user, I want **Lint** paused while an edit is open, showing the last committed result, so that half-typed text does not flicker with problems.
18. As an editor user, I want **Lint** never to block editing or saving, so that a style problem never stops my work.
19. As an editor user, I want **Lint** never to change the document, so that checking is always safe.
20. As an editor user editing a large document, I want problems in the **Node** I just changed updated at once, so that feedback keeps up with my typing.
21. As an editor user editing a large document, I want document-wide checks to run shortly after I stop typing, so that they never slow down an edit.
22. As an editor user, I want inconsistent indentation reported (tabs mixed with spaces, or a step that differs from the indentation unit), so that I find layout noise before it spreads.
23. As an HTML user, I want each place where the parser had to repair the markup (an unclosed or misplaced tag) reported, so that I know where tagy's tree may differ from a browser's.
24. As an editor user, I want duplicate **Attributes** on one **Element** reported, so that I catch a copy-paste mistake.
25. As an HTML user, I want start and end tags whose names differ only in case reported, so that the markup stays consistent.
26. As an HTML user, I want deprecated HTML tags reported, so that I can modernize old pages.
27. As a Markdown user, I want a heading that skips a level reported, so that the outline stays well formed.
28. As an editor user, I want **Trailing whitespace** reported, so that I can see it without turning on show-whitespace.
29. As an editor user, I want duplicate IDs in the document reported, so that I catch broken references.
30. As an editor user, I want an in-document link to a missing anchor reported, so that I catch dead links.

### Problems and Lint fixes

31. As an editor user, I want a row with a **Problem** to show its severity by color and symbol, so that I see problems while browsing the tree.
32. As an editor user, I want a **Problem** inside a collapsed subtree marked on the collapsed ancestor, so that collapsing never hides a problem.
33. As an editor user, I want a **Problems list** (a bottom pane in the TUI, a panel in web and app), so that I can review every **Problem** in one place.
34. As an editor user, I want selecting an entry in the **Problems list** to select its **Node**, so that I get to the problem in one step.
35. As an editor user, I want a one-click **Lint fix** for **Trailing whitespace**, so that I clean a line without formatting the whole subtree.
36. As an editor user, I want a one-click **Lint fix** for inconsistent indentation, so that I fix layout with the same result **Format** would give.
37. As an HTML user, I want a one-click **Lint fix** for tags whose names differ only in case, so that I fix it without editing by hand.
38. As a Markdown user, I want a one-click **Lint fix** for a skipped heading level, so that I fix the outline without editing by hand.
39. As an editor user, I want every **Lint fix** to be undoable, so that a fix I don't want costs nothing.
40. As an editor user, I want duplicate **Attributes**, duplicate IDs, and missing anchors reported without a **Lint fix**, so that tagy never guesses which one I meant.

## Implementation Decisions

### Seam with O1

- **Format** and **Lint fix** are first-wave **Intents** of the **Session**; both go through the
  **Edit pipeline** like every other edit. They add no new way to change the document.
- **Format** (document or subtree): translated into text replacements that touch only whitespace;
  the expected tree is the current tree with whitespace changed. If the reparse does not match,
  the **Intent** is refused and the document is unchanged. Every **Node** keeps its ID, so
  selection and collapse survive. Undo restores it in one step.
- **Lint** is read-only. Its **Problems** are part of the **Snapshot**: per row a severity marker
  (bubbled to the nearest collapsed ancestor), and the **Problems list** entries. Each **Problem**
  points to a **Node** ID and a source span, so it survives unrelated edits the same way selection
  does.
- New **Intents**: **Format** document; **Format** subtree; apply **Lint fix** (by **Problem**);
  select **Problem** (selects its **Node**).

### Format style

- First wave: a fixed default per **Dialect** (indent 2 spaces; attributes never wrapped).
- `.editorconfig` is the only other source, and only for indentation (`indent_style`,
  `indent_size`) and line ending (`end_of_line`). The host reads the file and passes the values in
  at Load, since the core has no file-system access.
- A tagy config file and detecting the file's existing style are not first wave (BACKLOG W17).

### What Format changes

- An **Element** whose children are all **Elements**: each child on its own line, re-indented to
  its depth.
- **Trailing whitespace** is removed, except in untouched content.
- Untouched content (indentation and **Trailing whitespace** inside are never changed), a fixed
  table in the core:
  - **Mixed content**: the inside of an **Element** with both **Text nodes** and **Elements**.
  - XML: an **Element** with `xml:space="preserve"` and its whole subtree; **CDATA**.
  - HTML: `<pre>`, `<textarea>`, `<script>`, `<style>`.
- Attribute lists are never wrapped, however long.
- **Trailing blank lines** are kept as they are (never collapsed or removed); a collapse option
  waits for W17.
- Markdown: **Format** is unavailable in the first wave (indentation carries meaning); the
  **Intent** is refused with that reason.

### Lint scheduling

- Runs on open and after each committed edit (an applied **Intent**, including Apply in the
  **Raw pane**). While an edit is open (**Detail panel** field being edited, or a **Raw pane**
  with unapplied changes) it pauses and the **Snapshot** keeps the last committed result.
- Rules come in two kinds:
  - Node-local rules look at one **Node**. After an edit only the changed **Nodes** are rechecked,
    so they fit inside the O1 50 ms per-**Intent** budget.
  - Document-wide rules look at the whole document. They run about 300 ms after edits stop and
    never delay the **Snapshot** of an edit; their results appear when they finish.
- Never blocks editing or saving (confy's Soft constraint).

### First-wave Lint rules

Fixed set; rules cannot be turned off or configured (BACKLOG W18).

| Rule | Kind | Formats | **Lint fix** |
|---|---|---|---|
| Inconsistent indentation (tabs mixed with spaces, or a step that is not the indentation unit) | node-local | XML, HTML | **Format** that subtree |
| Parser-repaired markup (unclosed or misplaced tag) | node-local | HTML | — |
| Duplicate **Attribute** | node-local | XML, HTML | — |
| Start and end tag names differ only in case | node-local | HTML | lowercase both |
| Deprecated tag | node-local | HTML | — |
| Heading skips a level | node-local | Markdown | set the level to one below the previous heading |
| **Trailing whitespace** | node-local | all | remove it on that line |
| Duplicate ID | document-wide | XML, HTML | — |
| In-document link to a missing anchor | document-wide | HTML, Markdown | — |

- Inconsistent indentation skips untouched content, matching **Format**. Its reference unit is
  the file's own dominant indentation unit (for this rule only), so a file indented with 4 spaces
  is not flagged line by line; it flags tabs mixed with spaces and steps that are not that unit.
  Its **Lint fix** still runs **Format**, which uses the **Format** style (default plus
  `.editorconfig`), so the fixed subtree may use a different unit than the one the rule measured.
- The **Trailing whitespace** fix and the indentation fix call **Format**'s own code, limited to
  that line or subtree, so they always give the same result as **Format** and skip untouched
  content the same way.
- Deprecated tags: the non-conforming elements in the WHATWG HTML Living Standard, section
  "Obsolete features" (e.g. `font`, `center`, `marquee`, `frame`, `big`, `tt`), hard-coded in the
  core and updated with tagy releases. Obsolete attributes (e.g. `bgcolor`) are not checked in the
  first wave (W18).
- **Problems** without a fix need a person to decide which **Attribute**, ID, or anchor is meant.

### Problems presentation (shared with Validate)

- Severity, three levels shared with **Validate**:
  - error (red ✖): **Validate** only; **Lint** never uses it, so it never looks like it blocks
    saving.
  - warning (yellow ▲): Duplicate **Attribute**, Duplicate ID, missing anchor, parser-repaired
    markup.
  - info (blue ●): inconsistent indentation, **Trailing whitespace**, tag case, deprecated tag,
    heading level skip.
  - A collapsed ancestor shows the most severe level in its subtree.
- Tree markers: a row with a **Problem** shows its severity by color and symbol; a **Problem**
  inside a collapsed subtree is marked on the collapsed ancestor.
- **Problems list**: TUI bottom pane; web and app panel. Selecting an entry selects its **Node**.
- **Validate** (O3) adds its own **Problems** to the same markers and list; it offers no fixes.

## Testing Decisions

- Same seam as O1: tests drive the **Session** only (load, dispatch, assert on **Snapshot** and
  serialized text).
- Test groups:
  - **Format** only changes whitespace: on fixtures and generated documents, the tree after
    **Format** equals the tree before except whitespace, IDs are kept, and undo restores the
    serialized text byte-for-byte.
  - Untouched content: **Mixed content**, `xml:space="preserve"` (including inheritance),
    **CDATA**, `<pre>`, `<textarea>`, `<script>`, `<style>` serialize unchanged after **Format**.
  - Style: fixed defaults per **Dialect**; `.editorconfig` indentation and line ending applied;
    Markdown **Format** refused with the document unchanged.
  - Subtree **Format** changes bytes only inside that subtree's span.
  - Each **Lint** rule: a positive and a negative fixture per format.
  - **Lint** never changes serialize output; pauses while an edit is open.
  - Each **Lint fix**: applies, is undoable, and the **Trailing whitespace** and indentation fixes
    equal **Format** on the same line or subtree.
  - Incremental **Lint**: after an edit, node-local **Problems** equal a full re-run.
  - Benchmarks: node-local **Lint** after one **Intent** on the 10 MB fixture stays within the O1
    50 ms budget; document-wide rules on 10 MB tracked in CI.

## Out of Scope

- **Validate** (O3), except that it shares the **Problems** presentation.
- Markdown **Format** (first wave).
- A tagy config file and style detection (W17); configuring or adding **Lint** rules (W18).
- Wrapping long attribute lists.
- Formatting **Declaration** bodies and **Front matter** (W10).
- Running **Format** on save.

## Further Notes

No open questions remain. Resolved on 2026-11-30: severity levels, **Trailing blank lines** kept,
the indentation rule's reference unit, the tag-case rule on HTML only, and the deprecated-tag
list.
