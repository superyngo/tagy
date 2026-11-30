# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| O3 | 2026-11-27 | 2026-11-30 | P1 | Plan **Validate** as its own feature: schema checks of structure, results shown with **Lint**; first wave XML only: DTD (parsed and translated to XSD, revised 2026-11-30) and XSD (pure-Rust crate, chosen after a `wasm32-unknown-unknown` build spike of `xsd-schema` vs `xmlschema`); no libxml2, no RELAX NG; decide how live **Validate** stays fast on large documents (incremental or deferred; O1 performance targets) | `docs/memo/2026-11-27-brainstorm.md` Validate section; spec draft `docs/spec/2026-11-30-validate.md` | M | Scope written into its own spec in `docs/spec/` |
| O4 | 2026-11-30 | 2026-11-30 | P1 | Parser spike for the tentative plan in the O1 spec Further Notes: `rowan` CST; one hand-written parser with an XML profile (strict + lenient for **Repair**) and an HTML profile, falling back to `html5gum` tokenizer + own tree building only if the HTML profile fails the corpus; `pulldown-cmark` offsets for Markdown. After O1 is approved, before production code. Also (decided 2026-11-30) the XSD crate spike for O3: `xsd-schema` vs `xmlschema` on `wasm32-unknown-unknown`, sharing fixtures and benchmarks; plus DTD-to-XSD translation, tried on XHTML 1.0 Strict and DocBook 4.5 | O1 spec Further Notes; `docs/memo/2026-11-27-brainstorm.md` item 7 | M | All pass: byte-identical round trip on corpora for all three formats; `wasm32-unknown-unknown` build; 10 MB meets the O1 targets, including one **Intent** through the **Edit pipeline** (partial reparse + compare) within 50 ms; lenient XML yields a **Repair** that parses; HTML tree differences from browsers acceptable. Pass → plan decided; fail → revisit the plan; one XSD crate chosen that builds for wasm and maps errors back to **Nodes**; 10 MB whole-document **Validate** time measured (input for W20); XHTML 1.0 Strict and DocBook 4.5 DTDs translated to XSD validate in the chosen crate, untranslatable DTD constructs listed (if this fails, DTD falls back to Watching, never a hand-written validator) |
| O5 | 2026-11-30 | 2026-11-30 | P1 | UI layout (構型) and sketches, owner-led. Sequencing (revised 2026-11-30): settle the O2 spec Further Notes, then O3, O4, O5 in order | `docs/memo/2026-11-27-brainstorm.md` (O2 銜接) | M | Owner approves a layout and sketches recorded under `docs/` |

## Pending verification

Landed, but the check needs a platform or pipeline not available locally.

| Item | Closed by | Verifies when | Fallback |
|---|---|---|---|

## Awaiting external

Blocked on a person or third party. **Not counted as open** — no amount of local work closes it.

| Item | Blocked on | Ready when |
|---|---|---|

## Watching

Known, deliberately not scheduled — each with the reason it is not a defect *yet*, the **trigger**
that would promote it to Open, and the date it was last re-read.

| Item | Why not now | Trigger | Re-read |
|---|---|---|---|
| W1 Scope decided 2026-11-27: no conversion between source formats; one shared tree parse / edit logic / UI; any tree has an **XML export**; Markdown nodes use **CommonMark XML** names | Exploration stage; nothing builds on it yet, so not an ADR (repo-docs 16) | First spec lands — restate there; ADR once a persisted format or public interface depends on it | 2026-11-27 |
| W2 Package formats — OOXML first, then EPUB and ODF (zip packages of XML parts, one shared packaging layer) | XML, HTML, Markdown first | XML editing ships | 2026-11-27 |
| W3 **Dialects** decided 2026-11-27: SVG and other XML dialects (RSS/Atom, MathML, XAML, plist, …) ship with XML on the one XML parser; per-dialect features are an extensible layer; **Dialect detection** by file extension first, then root element and namespace | Exploration stage; extension API not designed yet; 2026-11-30: first wave has a fixed default-wrap-tag table, no extension point, and detects by extension only (root element and namespace come with the first feature that needs them) | First spec lands — design the dialect extension point there | 2026-11-27 |
| W4 HTML-like templates (Vue, Svelte, JSX, BBCode) out of scope | Each needs its own parser; would slow the main line | Explicit owner request | 2026-11-27 |
| W5 Provisional 2026-11-27: **Mixed content** display — granularity defaults by auto rule (text among children → collapsed; element-only → expanded); user can toggle per **Node**; the state lasts for the editing session (W8) | Needs hands-on use to tune | First usable tree UI — re-evaluate after real use | 2026-11-27 |
| W6 Decided 2026-11-27, revised 2026-11-30: only an **Element** has children; every other **Node** is a **Leaf node** — **Text node** (**CDATA** is a flag), **Comment** (toggled with **Remark**; **Trailing comment** is not a **Node**), **Declaration** (XML declaration, PI, doctype, **Front matter**); text gains a tag or attributes only by **Wrap**. **Wrap** is both manual (user command) and automatic (an action only an **Element** allows, e.g. adding an **Attribute** to a **Text node**). Automatic **Wrap** tag: default from the **Source format** or **Dialect** (HTML: `span`; generic XML: empty, user fills it; a **Dialect** may supply one), always editable by the user; not allowed in Markdown | Exploration stage; not an ADR (repo-docs 16) | First spec lands — restate there | 2026-11-30 |
| W7 Decided 2026-11-27: whitespace-only **Text nodes** stay in the model and are written back unchanged on save. The tree hides only those containing a line break (indentation); same-line spaces such as `<b>a</b> <i>b</i>` show as content. Always shown inside `<pre>` and `xml:space="preserve"`, and always shown when it is a **CDATA** section (2026-11-30). A new **Node** copies its siblings' indentation | Exploration stage; not an ADR (repo-docs 16) | First spec lands — restate there | 2026-11-30 |
| W8 Decided 2026-11-27: each **Node** gets an internal ID at parse, stable for the editing session. Collapse state (W5) is not persisted across sessions; reopening falls back to the automatic default | Exploration stage; not an ADR (repo-docs 16) | First spec lands — restate there | 2026-11-27 |
| W9 Decided 2026-11-27: an **Element** row shows tag and **Attributes** on one line, truncated when long; selecting it opens a detail panel that edits **Attributes** as a key-value table (after confy) | Exploration stage; not an ADR (repo-docs 16) | First spec lands — restate there | 2026-11-27 |
| W10 Language-aware editors and formatters for **Declaration** bodies — first YAML/TOML **Front matter** with a confy-style key-value editor; later PI pseudo-attributes, DTD | Decided 2026-11-27 for **Front matter**, widened 2026-11-30 to all **Declarations**; not first wave; 2026-11-30: O1 keeps only the kind and body language fields, the extension point is designed with the first editor | Markdown editing usable and the detail panel (W9) exists | 2026-11-30 |
| W11 Decided 2026-11-27: architecture follows confy — `tagy-core` (pure Rust: parse, tree model, lossless edit, **Format**, **Lint**, **Validate**, all editor state; no file I/O, no C dependency, must build for `wasm32-unknown-unknown`), `tagy-tui` (ratatui, native), `tagy-ffi` (wasm-bindgen), `web/` (TypeScript UI), `tagy-tauri` (Tauri shell over the web UI, desktop and mobile, native file I/O only; editing runs in the in-webview wasm core) | Exploration stage; not an ADR (repo-docs 16) | First code lands — promote to an ADR and `docs/reference/ARCHITECTURE.md` | 2026-11-27 |
| W12 Decided 2026-11-30: **Value types** — the **Document tree** stores every value as its original string; types come from a schema (XSD/DTD, O3) or a **Dialect** as an optional layer for type-aware editing in the **Detail panel** and hints next to **Validate**; never blocks; first wave has none and no extension point (decided 2026-11-30) | Lossless storage needs strings; type-aware editing needs schemas or dialect tables first | **Validate** (O3) ships or the **Detail panel** (W9) exists | 2026-11-30 |
| W13 Decided 2026-11-30: text editing and navigation in the first wave, after confy — **Raw pane** (Tree or an always-editable text pane with Apply/Cancel once changed; view and write modes merged 2026-11-30) with two-way mapping (selection → source span, caret → **Node**) and a **Breadcrumb**; an XML-family file or Apply that does not parse gets a **Repair** proposal (errors plus diff) to accept, otherwise the **Raw pane** with errors marked | Exploration stage; specified in the O1 spec | First spec lands — restate there | 2026-11-30 |
| W14 Decided 2026-11-30: first wave also has undo/redo (every document-changing **Intent**, incl. Apply and **Repair**), move (up/down and into another parent; comments travel), copy/cut/paste (paste parses as a fragment in the target context, refused if it does not parse), and search and filter (tags, **Attributes**, **Leaf node** text) | Exploration stage; specified in the O1 spec | First spec lands — restate there | 2026-11-30 |
| W15 Streaming or partial loading for very large files (beyond the 50 MB warning threshold); first wave loads whole documents | Decided 2026-11-30 not first wave; whole-document load meets the O1 targets | Users hit the threshold often, or benchmarks miss the targets | 2026-11-30 |
| W16 Decided 2026-11-30: **Trailing whitespace** kept byte-for-byte, show-whitespace toggle in the **Raw pane** only (view state), never created by tagy; **Trailing blank lines** owned by the preceding **Node** (after confy: delete/move/cut carry them, copy and **Remark** do not), Markdown block separation always kept; the "Blank after" count was dropped 2026-11-30 (the **Raw pane** shows the spacing) | Exploration stage; specified in the O1 spec | First spec lands — restate there | 2026-11-30 |
| W17 **Format** style beyond fixed per-Dialect defaults + `.editorconfig` (indent, line ending): a tagy config file, and detecting the existing file's style | First wave keeps styles fixed to stay small (decided 2026-11-30) | Users ask to keep a house style `.editorconfig` cannot express | 2026-11-30 |
| W18 **Lint** rule configuration: turning rules off per project, custom rules | First wave ships a small fixed rule set (decided 2026-11-30) | A fixed rule produces noise users cannot silence | 2026-11-30 |
| W19 Schema catalog: mapping a namespace or DOCTYPE PUBLIC ID to a schema, so documents that declare only a namespace (SVG, modern XHTML, Office, Android) can be validated; likely belongs to the per-**Dialect** extension layer (W3) | First wave **Validate** uses only schema locations the document itself declares (decided 2026-11-30) | Per-**Dialect** features are planned, or users ask to validate namespace-only files | 2026-11-30 |
| W20 Incremental **Lint** and **Validate**: rechecking only changed **Nodes** (and their parents) instead of the whole document | First wave runs every **Lint** rule and **Validate** whole-document about 300 ms after edits stop, in the background (decided 2026-11-30); XSD crates may not support partial checks | 10 MB whole-document **Lint** or **Validate** too slow in the O4 spike or the CI benchmark | 2026-11-30 |
| W21 Schema-guided editing: offer only allowed child **Elements** on insert, schema-defined **Attributes** not yet present, and enum values as a picker (as confy does for enums) | First wave **Validate** only checks (decided 2026-11-30); needs a "what is allowed here" API the XSD crates may lack, and touches **Detail panel** and insert UI (O5) | XSD crate chosen and O5 layout approved | 2026-11-30 |
| W22 Duplicate ID skip by ID type: **Lint** skips only **Attributes** the schema declares as ID type, instead of skipping the whole rule when **Validate** ran | First wave skips the whole rule when **Validate** ran (decided 2026-11-30), which misses duplicates of an `id` the schema does not type as ID; the precise skip needs type info from the XSD crate | XSD crate chosen and exposes attribute types, or users report missed duplicate IDs | 2026-11-30 |

## Done

| ID | Finding | Closed by |
|---|---|---|
| O1 | First spec: node model, **Wrap**, whitespace, node identity, row layout, **Front matter**, plus the 2026-11-30 simplification review — `docs/spec/2026-11-27-document-tree.md` approved 2026-11-30 | commit `docs: approve the O1 spec` |
| O2 | **Format** and **Lint** spec: style, untouched content, rule set, **Lint fixes**, **Problems** presentation — `docs/spec/2026-11-30-format-and-lint.md` approved 2026-11-30 | commit `docs: approve the O2 spec` |
