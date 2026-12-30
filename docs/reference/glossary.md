# Glossary

Canonical vocabulary for tagy. Code identifiers, UI strings, commit messages, and every other
document use these terms. A new term gets its entry here in the same commit.

**Source format**:
The markup language a file is written in: XML, HTML, or Markdown. Package formats (OOXML, then
EPUB and ODF) are planned later. tagy edits a file in its own source format and never converts
between them.
_Avoid_: Language, file type.

**Dialect**:
A vocabulary on top of a **Source format**, chiefly XML: SVG, RSS/Atom, MathML, XAML, plist,
and so on. A dialect shares its source format's parser and **Document tree**; it only adds
features of its own (e.g. an SVG preview) through an extensible layer.
_Avoid_: Format, schema, flavor.

**Dialect detection**:
Choosing a file's **Dialect**: by file extension first, then by root element name and
namespace when the extension is ambiguous (e.g. `.xml`).
_Avoid_: Sniffing, format detection.

**Document tree**:
The tree tagy builds from one file, shared by every **Source format**: one parse, operation, and
UI model for all of them.
_Avoid_: DOM, AST.

**Node**:
Any single item in the **Document tree**; the umbrella term for everything the user navigates
and operates on.
_Avoid_: Entry, item.

**Element**:
A **Node** with a tag name, an ordered set of **Attributes**, and ordered child **Nodes**. The
markup counterpart of confy's key–value pair.
_Avoid_: Tag (the name only), key.

**Attribute**:
A name–value pair on an **Element**.
_Avoid_: Property, field.

**Text node**:
A **Leaf node** holding character data between or inside **Elements**. It has no tag, no
**Attributes**, and no children. Text that carries attributes, such as `<b class="x">world</b>`, is an **Element** whose only
child is a Text node. A Text node is one variant of **Leaf node**.
_Avoid_: String, value, implicit text, explicit text.

**Validate**:
Checking a document's structure against a schema and reporting violations: now a DTD, later also an XSD.
Separate from **Lint**, which checks style; results are shown in the same place and run on the
same schedule. Never blocks editing or saving.
_Avoid_: Lint, verify, check.

**Wrap**:
Putting a new **Element** around a **Text node** (or other **Nodes**); the only way text gains a
tag or **Attributes**. **Unwrap** is the inverse: remove the **Element** and keep its children.
Wrap runs on a user command, or automatically when the user does something only an **Element**
allows (e.g. adds an **Attribute** to a **Text node**). An automatic wrap pre-fills a tag from the
**Source format** or **Dialect** (empty for generic XML), which the user can change; Markdown does
not allow automatic wrap.
_Avoid_: Promote, lift.

**Format**:
Rewriting a document's indentation and layout on explicit user command. Never runs on save;
saving writes whitespace back unchanged.
_Avoid_: Beautify, pretty-print, auto-format.

**Front matter**:
The metadata block at the top of a Markdown file (`---` YAML or `+++` TOML). Not part of
CommonMark; tagy keeps it as one **Declaration** of kind `front_matter` with body language `yaml`
or `toml`, written back unchanged.
_Avoid_: Metadata block, header, YAML header.

**Lint**:
Checking a document and reporting problems (e.g. inconsistent indentation) without changing it.
Runs after each committed edit, paused while an edit is open; never blocks editing or saving.
_Avoid_: Validate (reserved for schema checks), fix.

**Mixed content**:
An **Element** whose children interleave **Text nodes** and **Elements**, as in
`<p>Hello <b>world</b>!</p>`. Order and whitespace may be significant. How the tree shows it is
provisional (W5 in `docs/plan/BACKLOG.md`).
_Avoid_: —

**XML export**:
Writing any **Document tree** out as standard XML: HTML as XHTML, Markdown in the **CommonMark
XML** vocabulary. The only output besides saving in the **Source format**.
_Avoid_: Conversion, translation.

**CommonMark XML**:
The XML vocabulary defined by the CommonMark spec (`cmark -t xml`): `document`, `heading`,
`paragraph`, `list`, and so on. tagy names Markdown **Nodes** with it.
_Avoid_: Markdown AST.

**Session**:
One open document in `tagy-core`: its **Document tree** plus all editor state (selection,
collapse). The selection is one **Node**, or several side by side in one parent. The only interface hosts (TUI, web, app) use, and the one seam tests use.
_Avoid_: Editor, buffer, workspace.

**Problem**:
One finding from **Lint** or **Validate**: a severity, a message, and the **Node** it belongs to (by
ID). Shown as a tree marker and in the **Problems list**; never blocks editing or saving.
_Avoid_: Diagnostic, error (only one severity), warning, issue.

**Schema location**:
Where a document says its schema lives: a DOCTYPE SYSTEM ID, a location in `xsi:schemaLocation`,
or `xsi:noNamespaceSchemaLocation`; a local path or a URL. With the internal DTD subset, the only schema
source **Validate** uses. Now only that of the DOCTYPE is used, and a URL only when its DTD is built in.
_Avoid_: Schema hint, namespace (a name, not a location), PUBLIC ID.

**Resource request**:
The core asking the host for one file it needs (a schema, an included schema, a DTD external
entity) through the **Snapshot**; the host answers with an **Intent**. The core does no I/O, and asks for no
address in the network.
_Avoid_: Fetch request, schema request, download.

**Problems list**:
The list of every current **Problem** (TUI bottom pane; web and app panel). Selecting an entry
selects its **Node**.
_Avoid_: Error list, diagnostics panel.

**Lint fix**:
A one-click **Intent** that resolves one **Problem** of a few **Lint** rules. Undoable; may change
content, unlike **Format**, which changes only whitespace.
_Avoid_: Quick fix, auto-fix, Format.

**Intent**:
One user action dispatched to a **Session** (e.g. **Wrap**, rename tag, add **Attribute**).
Atomic: it applies fully or is refused and leaves the document unchanged.
_Avoid_: Command, mutation, action.

**Edit pipeline**:
How every **Intent** that changes the document runs: translate it into text replacements on the
source plus the expected tree, reparse the smallest enclosing **Element**, and commit only if the
result matches the expected tree; otherwise refuse. The one place edits are applied and refused.
_Avoid_: Mutation path, splice engine, apply step.

**Snapshot**:
Everything a host draws for a **Session** at one moment: the **View rows**, the selection, the
**Detail panel** content, the **Breadcrumb**, and the **Raw pane** state. Serializable, so it crosses the wasm boundary.
_Avoid_: State, view model.

**View row**:
One line of the tree as shown: a **Node** ID, depth, kind, and display text. A hidden
whitespace **Text node** has none; a collapsed **Element** is one row.
_Avoid_: Line, item.

**Detail panel**:
The pane that shows the selected **Node** in full: an **Element**'s **Attributes** as a
key-value table, or a **Text node**'s whole text.
_Avoid_: Inspector, properties pane.

**Leaf node**:
Any **Node** other than an **Element**: no tag, no **Attributes**, no children. Variants:
**Text node** (optionally **CDATA**), **Comment**, and **Declaration**. Only an **Element** has
children.
_Avoid_: Special node, non-element node.

**CDATA**:
A `<![CDATA[ ]]>` section in XML. tagy treats it as a **Text node** with a CDATA flag: shown with
a marker, edited as plain text, written back inside its original shell.
_Avoid_: CDATA node, raw text.

**Comment**:
A **Leaf node** holding the text inside `<!-- -->`, placed at its source position among its
parent's children. Shown dimmed; all Comments can be hidden with one view toggle.
_Avoid_: Remark (the toggle, not the node), note.

**Extent**:
What goes with a **Node** when it is deleted, moved, or cut: the **Node**, its leading comments
(directly above, no blank line between), its **Trailing comment**, and its **Trailing blank
lines**. Copy, **Remark**, and **Wrap** use the **Node** alone. Unlike confy's Block, it includes
leading comments.
_Avoid_: Block (confy's term, which excludes leading comments), span, range.

**Trailing comment**:
A comment on the same line after a **Node**. Not a **Node** and not a **View row**: shown in the
**Detail panel**; part of its **Node**'s **Extent** (after confy).
_Avoid_: Inline comment node.

**Match**:
A **Node** whose text contains the searched text: its **View row**'s text as shown, or its
**Trailing comment**. Upper and lower case are the same.
_Avoid_: Hit, result.

**Syntax color**:
The color of a part of a text that comes from what it is: a tag, a name, a value, a mark such as `<`, a comment, a
**Declaration**, a heading. The core says which part is what, the host which color it has.
_Avoid_: Highlight (which could be a **Match**), theme.

**Filter**:
A view that shows only **Matches** and their ancestors. Never changes the document.
_Avoid_: Search (which only finds), hide.

**Remark**:
The toggle that turns a **Node** (or adjacent siblings) into a **Comment**, and back. Turning
back succeeds only when the comment text parses as markup in its parent's context; otherwise it
is refused.
_Avoid_: Comment out, disable.

**Declaration**:
A **Leaf node** with a kind and a raw body: XML declaration, processing instruction, doctype
(XML or HTML), **Front matter**, or a link definition of Markdown. Carries a body language (e.g. `yaml`, `toml`, `dtd`) so
language-aware editors and formatters can be added later; the first wave edits it as raw text.
**Format** and **Lint** never touch it.
_Avoid_: Metadata node, header, prolog.

**Value type**:
Optional information about what an **Attribute** value or text should hold (integer, date,
enumeration, color, …), supplied by a schema or a **Dialect**. Drives type-aware editing and
hints only; the **Document tree** always stores the original string.
_Avoid_: Data type, KIND (confy's column), scalar type.

**Raw pane**:
The surface that shows the whole document as text instead of a tree. Always editable: while its
**Document buffer** equals the document it is a plain view; once it has unapplied changes it
offers Apply and Cancel. A view of the **Session**, never a second source of truth; mapped both
ways to the tree (selection → source span, caret → **Node**).
_Avoid_: Raw view, Raw write (merged 2026-11-30; confy keeps both), raw mode, source view, text editor.

**Document buffer**:
The whole-document text in the **Raw pane**; it has unapplied changes when it differs from the document, until Apply or Cancel. Differing from the document is not the
same as the document differing from disk (unsaved).
_Avoid_: Buffer (alone), draft.

**Breadcrumb**:
The path of tags from the root to the selected **Node**, shown in Tree and **Raw pane** alike;
picking a segment selects that ancestor.
_Avoid_: Path bar, crumbs.

**Repair**:
tagy's proposal for an XML-family text that is not well-formed: each error (line, column, reason)
and the proposed changes as a diff. Applied only when the user accepts; declining opens or keeps
the **Raw pane** with the errors marked.
_Avoid_: Auto-fix, recovery, Lint fix.

**Trailing whitespace**:
Spaces and tabs at the end of a line, before the line break. Kept byte-for-byte; only an edit to
that text or **Format** changes it. In Markdown, two or more are a hard line break.
_Avoid_: Trailing blanks (ambiguous with **Trailing blank lines**), trailing spaces.

**Trailing blank lines**:
The run of blank lines right after a **Node**; part of its **Extent** (after confy's Block).
_Avoid_: Trailing blanks (ambiguous with **Trailing whitespace**).

**Move**:
Repositioning a **Node**: up or down, swapping it with its neighbouring sibling and skipping
hidden whitespace; or into another parent, before, after, or inside a target **Node**. Keeps the
**Node**'s ID and its subtree's IDs.
_Avoid_: Reorder, drag, reposition.
