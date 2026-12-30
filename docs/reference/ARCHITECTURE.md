# tagy architecture

Current state only — see [ADR 0001](../adr/0001-tagy-architecture.md) for why.

## Workspace

- `Cargo.toml` (root): a Cargo workspace. Three members, and the profile `wasm` for the web build.
- `crates/tagy-core`: the core, no host code. Pure Rust, `publish = false`; no file I/O (see
  its own `tests/no_fs_gate.rs`); builds for `wasm32-unknown-unknown`
  (`cargo check -p tagy-core --target wasm32-unknown-unknown`).

- `crates/tagy-tui`: the terminal host, binary `tagy`, `publish = false`. Browses, edits, searches and saves.

- `crates/tagy-ffi`: the **Session** for JavaScript, `publish = false`.
- `web/`: the browser host, in TypeScript. It does all that `tagy-tui` can.

No `tagy-tauri` yet — it lands with the plan that first needs it.

## tagy-core

- `src/syntax/`: the rowan syntax layer. `mod.rs` holds the `SyntaxKind` vocabulary and the
  `rowan::Language` impl (one vocabulary for all Source formats). `xml.rs` is a
  hand-written strict-mode XML lexer/parser, ported from `spike/parse/src/xml.rs`'s strict
  profile — well-formedness only, no DTD validation. `faults` runs the same parser past every error with a sure
  fix, for a **Repair**. More than
  `MAX_DEPTH` (1,000) Elements inside each other is an error: the parser and the walks over the
  tree recurse, and a part parsed for an edit counts the levels around it.
  `html.rs` (M34) parses HTML, any text without an error. `SourceFormat` says which of the three reads a document; the
  end of the file name decides. `html5gum` finds the tags, comments and
  declarations, and what is between them is text. Its own rules build the tree: end tags HTML lets out, tags without
  content, SVG and MathML. An end tag that closes nothing is one `STRAY_END_TAG` token, which `project` leaves out.
  Elements deeper than `MAX_DEPTH` stand beside each other.
  `markdown.rs` (M35) parses Markdown, any text without an error. `pulldown-cmark`
  finds what is where, and the Nodes are made straight from that, without a syntax tree. Marks and blank lines are in no
  Node. A text in a quote or an item has its lines without the marks before them, so there its `content` is not the same as
  the source at its span.
  `parse_at` parses some of the blocks at the top level, told of the definitions in the others.
- `src/tree/`: the Document tree. `node.rs` defines `Node`/`NodeId`/`NodeKind` (W8, §Document
  tree), plus a source span per editable span (a Leaf's content span — a Declaration's is its body
  only, delimiters excluded — an Element's open/close tag-name spans and whole open-tag span), and
  a whole-Node span (delimiters included) used to splice `InsertNode`/`DeleteNode`/`Wrap`/
  `Unwrap`/`Remark`/`Unremark`/`Move`.
  `project.rs` walks a parsed rowan tree into the ordered top-level Nodes, assigning `NodeId`s
  depth-first in source order, capturing those spans, and returning the next never-yet-used id
  alongside the Nodes so `Session::load` can seed its own id allocator.
  `view.rs` flattens that tree into View rows, applying the default collapse rule (W5, W9) and a
  session-only collapse-state override, for one Node or for all (M28); a hidden-whitespace Node (`edit::is_hidden_whitespace`,
  W7) produces no row at all (M16), neither does a **Trailing comment**
  (`edit::is_trailing_comment`, M17) or the blank before one (M23) — the `<pre>`/`xml:space="preserve"` exception stays later
  work. Its rows borrow their Node and carry a `Fold` (`None` when there is no child row to show);
  `Session::snapshot` builds owned text only for the rows inside the window (M21).
  `search.rs` finds the **Matches** (M25). Every Node carries whether it is one and how many are
  inside it (`Found`), so stepping needs no list. `count_all` searches every Node, on a new text;
  `count_run` only the run an edit replaced, two Nodes on either side, whose row or **Trailing
  comment** can depend on it, and the sums of the ancestors. `history.rs` calls it for every
  `Part`, and debug builds compare the result with a new search.
- What a host needs beside **Intent** and **Snapshot**: `Session::open` takes a file's bytes (UTF-8 only;
  a byte order mark is kept aside) and `bytes` gives them back; `uses_crlf` says how the file ends its
  lines; `check_new_attribute` checks a name before its value is asked for. **Intent**, **Snapshot** and
  `Refusal` can be serialized with `serde`, for a host in another language (M27).
- `src/reason.rs`: why something was refused or is not well-formed, as a `Reason`. `Reason::text` tells it
  in a `Language`, English or Traditional Chinese; both stand in one `match`, so none can be missing. The
  host chooses the language. `Reason::Internal` is for what no key or click can cause, always in English.
- `src/edit.rs`: the Edit pipeline mechanism (§Edit pipeline). An edit is worked
  out first and made after (M24). `parse_run` parses only a `Run`: the few siblings the edit touches,
  wrapped in an Element of their own. For a change to an Element's tags that is the tags without the
  children (`tags_only`). Outside the root Element the run is the whole document, and a run that does
  not parse is refused with the reason the whole document gives. `put` then changes the text and the
  tree in place and moves the spans of every Node after the run (`Node::shift`). In debug builds the
  Session compares the tree with a fresh parse after every change (`matches_text`).
  In HTML a run is parsed as what stands at its place (`html::parse_at`, M34): with the tags around it, with what is
  still open before it, and with the next tag after it, which must end the same Elements as before. When it does not, the
  edit would change other Nodes, and is refused. An end tag that closes nothing has no Node, so a run reaches up to
  its neighbors (`span_of`).
  `apply` works out a content edit: the new Nodes get their old ids in document order (`assign_ids`)
  if the caller's shape check passes — otherwise a `Refusal` and the Session is untouched;
  `assert_same_shape_except` checks that only this one Node changed.
  `apply_kept` is for `Wrap`, `Unwrap` and an insert into a self-closing Element (M29): the caller
  says where the old Nodes are afterwards, and `carry_over` gives them their ids while the white
  space between them changes. `moved_lines` moves the lines of a Node sideways, except where white
  space is content (**CDATA**, declarations, values of **Attributes**, `xml:space="preserve"`).
  Every text knows whether white space is content where it stands, `xml:space="preserve"`
  (`project::mark_space`, M29): `parse_run` tells the new Nodes, and `put` tells the children again
  when only the Element's tags changed. There, no edit adds, moves or removes spaces of its own.
  `apply_structural` is the M4 counterpart for Intents that change Node count: its run is the
  replaced siblings and the plain Text on either side, `splice` carries the untouched Nodes' old
  ids and assigns fresh ids, recursively, to the range the edit actually touched. `splice` also tolerates special shapes, ahead of that default: a removal, whose
  spliced-out text may reach into the plain Text on either side (a delete's line break, indentation
  and **Trailing blank lines**) and joins what is left of the two — `removal_shape` (M22) carries
  the left one's id, or the right one's when nothing of the left is left;
  `trailing_blank_run_len` returns the byte length of the blank-line run in a hidden-whitespace
  Node's own content (0 when it has fewer than two line breaks).
  `apply_swapped` (M36) is for `Move`, which knows where every Node lands: the two swapped groups (a Node with its
  leading comments and **Trailing comment**) change place, and each Node gets its old id by its place, checked by
  content. White space between them keeps its ids by place, also when the lower group's **Trailing blank lines** have
  joined it; `splice` has no shape for a move.
  `is_hidden_whitespace`
  (also M7) is the "produces no View row" rule
  (W7: a plain Text Node, whitespace-only, containing a line break) that `Move` uses to find a
  target's "neighbouring sibling"; `view.rs` reuses it to actually hide those rows too (M16; the
  `<pre>`/`xml:space="preserve"` exception stays later work). `is_trailing_comment` (M17) is the
  same kind of rule for a **Trailing comment**: a Comment with a Node other
  than a Comment before it on the same line, and at most spaces and tabs between (M23). A second
  Comment on the line keeps its row and belongs to no Node; so does one right after the parent's
  open tag. A leading comment must start its own line. `trailing_comment_of` asks the same from the
  Node's side; every widening below and `Session::trailing_comment` go through it. `view.rs` hides
  those rows too, and `Session::trailing_comment` is the read-only query method for its text;
  `Detail::trailing_comment` also gives its ID, so a host can send `EditComment` or `DeleteNode`.
  Deleting one takes the blank before it and leaves the blank lines after it, which are its owner's. `widen_for_trailing_comment` (M18) is the same shape as
  `widen_for_trailing_blank`, one sibling slot forward: `delete_node`'s own removal widens past
  the target's own Trailing comment too, when `is_trailing_comment` says it has one, before the
  existing Trailing-blank-lines widen runs again starting from that swallowed comment's own
  index — `move_to`'s own removal step reuses it unchanged too (M19), chained the same way;
  `mv`'s own `Down`-direction swap reuses it too (M20), to widen its own partner search past the
  target's own Trailing comment first, and `hi`'s own matching-ahead widening. `widen_for_
  preceding_comment` (M20) is the backward mirror of `widen_for_following_comments`: resolves a
  Node a backward search already picked to its real owner when it is itself a Trailing comment
  attached backward to whatever precedes it — `mv`'s own `Up`-direction search.
  `apply_placed` (M36) is the second half of `MoveTo`: the first is a removal like a delete's, and this one puts the
  moved Nodes in and gives them their ids back through `carry_over`, also when their lines moved sideways. What was
  moved has to begin and end as Nodes of its own, else it would join a text beside it; only an HTML Element without an
  end tag may go on after it. Into an Element of one tag, `MoveTo` uses `Kept::Filled` as an insert does, then
  `carry_over`. `widen_for_trailing_blank` and `widen_for_leading_comments` are shared with
  `delete_node`, through `Session::extent`.
- `src/format.rs`: **Format** (M30). Writes the text of the document, or of some siblings, again as one
  replacement; `edit::apply_spaced` then checks that only white space differs, and keeps every ID. `Content`
  tells what the white space among siblings is: layout, part of a text, or something to leave as it is.
  `common_unit` is the file's own indentation, the one most children have; two spaces without one. A host
  can give a `FormatStyle` (`Session::set_format_style`), which comes first. Its line ending is for the whole
  document, also in what **Format** leaves as it is, as XML reads every line ending the same.
  In HTML a line break shows as a space between two inline tags. So `Flow` tells whether a reader sees white space among
  the siblings, and where he does, a new one is added only beside an Element of `BLOCKS` (M34). An Element without an end
  tag ends at `content_end`, before the white space that leads to the next tag.
- `src/lint.rs`: **Lint** (M31). One walk over the tree finds the IDs, `id` and `xml:id`; those that more than one
  Element has are the **Problems**. The result names Nodes by ID and stays until the next `Intent::Lint`. The core has no
  clock: `Problems::check_due` in the **Snapshot** says that the document has changed since the last check, and the host
  sends the Intent when nothing was done for a moment. The marks are in a list by Node ID, for the Node itself and for
  what is inside it, so a drawn row only looks one up. `Session::problems` gives the entries of a window.
  In HTML `Page` walks instead (M34): it also looks at the text between the Nodes, where end tags that close nothing are,
  and reports them at the Element around. For Markdown `lint/markdown.rs` walks (M35): levels of headings, and links to an
  anchor that neither a heading nor an ID gives. `Intent::FixProblem` is the **Lint fix** of an entry, which `Problem::has_fix`
  announces.
- `src/dtd/`: the DTD of the document, for **Validate** (M32). `mod.rs`
  has `Schema`: with `Intent::Lint` it looks at the DOCTYPE, and reads the DTD again only when that is another text. A
  file it needs is a **Resource request**, `resource_request` in the **Snapshot**, one after the other; the host answers
  with `Intent::ResourceLoaded`, and no path is asked for twice. An address in the network is never asked for: Apple's
  DTD for `.plist` and that of SVG 1.1 are built in (`plist.dtd`, `svg11.dtd`), any other gives a reason. `read.rs` puts
  the parameter entities in and reads the declarations, with limits for size, files and depth; `model.rs` is the result.
  `order.rs` makes the content of each **Element** into steps: which child may come after which.
- `src/validate.rs`: **Validate** (M32), in place of **Lint** when there is a DTD that declares an **Element**. One walk
  over the tree, names compared as written. IDs, and references to them, are looked at after it. When the last file
  comes, `Intent::ResourceLoaded` runs the check itself. This differs from the **Validate** spec in two ways, by the owner
  2026-12-25: a DTD is checked as a DTD, not turned into an XSD, which refuses correct XHTML and SVG; and nothing is
  loaded from the network. XSD is not built (O70 in the backlog).
- `src/history.rs`: undo and redo (M22). A `Step` is one `Part`, or two for
  `MoveTo`, plus both selections. A `Part` is one edit's `Run`, with the changed stretch of its text
  and of its document-order id list, before and after, so no Intent needs undo code of its own. Undo
  puts the text back, parses the run, and hands the stored ids out again; a refused `MoveTo` takes
  its first `Part` back the same way. Also tracks which step was last saved.
- `src/buffer.rs`: the **Document buffer** (M26): what the **Raw pane** shows. It holds a text only
  while that differs from the document, plus line starts, the caret and the typed undo steps
  (letters up to the next word are one step). `Session::raw` is `Some` while the pane is shown;
  `check_applied` refuses edits, `ShowTree` and `Redo` of the document while something is typed.
  `Apply` goes through `edit::apply_text`: the one stretch that differs becomes a `Splice` in the
  smallest run around it, or in the open tag alone, or else the whole document, so it is an ordinary
  `Part` to undo. `from_tag` first moves a typed or deleted Node to where its tag starts; compared as
  text it can seem to be inside the next end tag. `match_ids` keeps the id of a Node with the same text, and of an Element with the
  same open tag, or tag. `Session::path_at` gives the Node at the caret; its ancestors open only on
  `ShowTree`. The **Snapshot** then has `raw` instead of rows, for the lines in the window.
- `src/colors.rs`: the **Syntax colors** (O76): which part of a text is a tag, a name, a value and so on, as `colors` in
  a `ViewRow` and a `RawLine`; the hosts choose the colors. In the tree they come from the **Node**. For the **Raw pane**
  one line is read at a time, not parsed: the **Document buffer** keeps what is open at the start of each line (`Open`)
  down to the last one that was shown, and after a change reads on until a line starts as before. The first 10,000 bytes of a row or a line have colors. In
  Markdown some cases differ from the parser: code by indentation, a heading underlined with `===`, emphasis or code
  over more than one line, and Markdown marks inside blocks of HTML.
- `src/repair.rs`: the **Repair** proposal (M26): every error with its line and column, the text with
  all fixes made, which the strict parser has to accept or there is no proposal, and the rows that
  show it, built only for the window. `Session::load` opens any text: without a tree (`nodes` is
  empty) either `Session::repair` waits for `AcceptRepair` or `DeclineRepair`, or the **Raw pane** has
  the errors marked. The first tree has no undo step before it. `Session::errors` is for a host that
  cannot ask.
- `src/edit/markdown.rs` / `src/session/markdown.rs` (M35): the same for Markdown. An edit parses the blocks at the top
  level that it touches and one on either side; when one of these is another one after it, or a definition of a link or a
  footnote changed, the whole text. A tag or an Attribute is written nowhere as such, so `session/markdown.rs` writes
  the marks for each kind of edit, sometimes in more than one way; what comes out has to parse to what was asked for, with
  every other Node as it was. `src/session/markdown_nodes.rs` does the same for edits that change which Nodes there are:
  `replace_blocks` writes blocks in place of others, and `edit::markdown::restructure` compares the new tree with a `Want`.
  A list item that `MoveTo` takes to a parent that is no list goes into the list beside its new place, else it brings a
  new one, numbered from 1 where it stands under a text (M36).
- `src/session/drag.rs`: `Session::drop_at` (M36), a query for a drag over the tree: from the moved Node, the View row
  under the pointer, the zone of it (`DropZone`) and how far in the pointer is, the `MoveTo` to send and the line or
  frame to draw (`DropPlace`), nothing, or why not. It makes only checks that the kinds of the Nodes answer; `MoveTo` can
  still refuse. Of the levels below the last row of a subtree it takes the nearest one where the Nodes can be.
  `Session::dragged` gives the View rows that go, with the comments of the Node.
- `src/session.rs` / `src/snapshot.rs`: the Session seam — the only public surface (`Session::
  load`, `dispatch`, `snapshot`, `serialize`, `mark_saved`, `copy`, `cut`, `trailing_comment`) and
  the Snapshot/View row shapes hosts read. Every edit ends in `Session::finish`, which records the
  undo step, moves the selection to a Node with a View row, and opens closed ancestors (M22).
  The Session keeps the list of rows between Snapshots until they change (M33);
  a debug build lists them again each time and compares.
  `placed_insert` and `whole_lines` give an inserted Node its own indented line and take a deleted
  one's whole lines, and `fitted` moves the lines inside an inserted Node to its new depth (M29);
  `MoveTo` takes a Node out as a delete does and puts it in through `placed_insert` (M36). Its **Trailing blank
  lines** go along, unless it becomes the last child, or comes where white space is content. The Attribute Intents change only that Attribute's
  bytes, found by `project::attribute_spans`. The Snapshot carries `can_undo`, `can_redo` and
  `unsaved`. The Snapshot also carries the selection (M21): its index
  among all rows, the Breadcrumb, and the Detail panel content, for every Node kind;
  `ToggleCollapse` moves the selection to the collapsed Element when it would hide it, and so do
  `CollapseAll` and `CollapseLevel` (M28), which close Elements at the top too. Several Nodes are the siblings between `Session::anchor`
  and the selected one (M29): `ExtendSelection` and `SelectTo` set them, `targets` gives them to
  `DeleteNode`, `Wrap`, `Remark`, an insert beside, `copy`, `cut` and `MoveTo`, and any other Intent that is
  done ends them. After `MoveTo` moved them they stay selected (M36); under the **Filter** it is refused, as `Move` is. The Snapshot gives their number and rows (`Several`), not each ID, so 100,000 of them stay fast.
  Three Source formats: XML, parsed strictly, HTML (M34), and Markdown (M35), where a closed row also has a `preview`: the
  beginning of the text inside. `has_root` tells a host whether an insert at the only top Element goes inside it.
  Intents: `SelectNode`/
  `ToggleCollapse` (read-only, M1); `ExpandAll`/`CollapseAll`/`ExpandLevel`/`CollapseLevel`
  (read-only, M28); `EditText`/`RenameTag`/`SetAttribute`/`RemoveAttribute` (M2);
  `RenameAttribute`/`EditComment`/`EditDeclaration` (M3) — none of which change the tree's shape;
  the Intents that change Node count or order, Node-only except `DeleteNode`, which M9/M10 gave
  Extent-awareness for **Trailing blank lines** and leading comments, and M18 gives it for
  **Trailing comment** too; `MoveTo`, which M12/M13 give the same for **Trailing blank lines**
  and leading comments, and M19 gives it for **Trailing comment** too; and `Move`'s own `mv`
  (Up/Down), which M14 gives Extent-awareness for **Trailing blank lines**, M15 gives it for
  leading comments, and M20 gives it for **Trailing comment** too, completing all three Extent
  pieces for every structural Intent (M17 gives **Trailing comment** its own detection, View-row
  hiding, and read-only query method first). `Wrap`/`Unwrap`/`Move`
  carry the affected Node(s)' ids across the edit; `Remark`/`Unremark` do not — a `Remark`'d Node
  (or run of adjacent siblings — a hidden-whitespace gap between named targets is tolerated
  since M16, a real-Node gap still refused) becomes a Comment with a fresh id, and `Unremark`
  gives every
  restored Node a fresh id too (§Node identity). `Remark` targets `Vec<NodeId>`, the first
  multi-target Intent: refused unless every id exists, shares one parent, and the set's indices
  (sorted) are a contiguous, gap-free, repeat-free run. `Move` takes a `MoveDirection` (`Up`/
  `Down`) and swaps the target with its nearest sibling in that direction that isn't
  `is_hidden_whitespace` — same parent only. M14 widens `mv`'s own swap forward from whichever
  swap endpoint has the larger original sibling index (`hi`, regardless of whether that is the
  Intent's own target or its swap partner), via `edit::widen_for_trailing_blank` (M9/M12,
  unchanged) — `hi`'s own Trailing blank lines travel with it, through
  `move_trailing_blank_shape`; the other endpoint's own side needs no change, since the gap
  strictly between the two swapped Nodes already travels correctly as part of `move_shape`'s own
  preserved middle, unaffected by its content (see the M14 plan, "Why only one side needs
  widening"). M15 widens both endpoints again, this time backward, each past its own
  leading-comment chain (`edit::widen_for_leading_comments`, M10/M13, unchanged on `Up`;
  `edit::widen_for_following_comments` resolving a found comment to its real owner on `Down`) —
  both chains travel through the new `move_leading_comments_shape` (see the M15 plan, "Why this
  isn't M14's finding repeated"). M20 fixes the partner search itself, the trailing-side mirror
  of M15's two fixes — `Down` widens its own search's start past `target`'s own Trailing
  comment first (`edit::widen_for_trailing_comment`, M18, unchanged), `Up` resolves whatever its
  backward search finds to that comment's real owner (`edit::widen_for_preceding_comment`) — then
  widens `hi`'s own matching ahead past its own single Trailing comment too (chained ahead of
  M14's own Trailing-blank widening, the same M18/M19 composition), while `lo`'s own, already
  inside `old_range`, is reordered to the tail of the replacement text; both travel through the
  new `move_trailing_comments_shape` (see the M20 plan, "Why this mirrors M15, not repeats it").
  `MoveTo` (M11; M12 grows its own best-effort
  Trailing-blank-lines carry; M13 grows its own always-carried leading-comments carry; M19
  grows its own always-carried Trailing-comment carry)
  repositions a Node before, after, or inside any target Node, anywhere in the tree: two
  sequential internal edits — `delete_node`'s own removal, widened by
  `edit::widen_for_leading_comments` (backward, M13), then `edit::widen_for_trailing_comment`
  (forward, M19) and `edit::widen_for_trailing_blank` (forward again, chained from the
  comment-widened index, M12) the same way `delete_node` chains them — then `insert_position`
  (extracted from `InsertNode`'s own position-match logic, so both Intents share it) against
  the post-removal tree, re-located by the target's id so a same-parent move to a non-adjacent
  position falls out for free — followed by `edit::carry_moved_ids` to give the relocated
  content back its own old ids, now reaching one slot further when a Trailing comment was
  carried too. The captured leading comments (plus their own separators) and the moved Node's
  own Trailing comment, if any, are always carried, unconditionally — a Comment's own markup
  delimiter never risks the plain-Text-to-Text merge a trailing *blank-line* run can. Before
  appending that blank-line run, `move_to` checks whether the destination's insert point is
  already followed by hidden whitespace; if so it inserts the moved Node (plus its own always-
  carried Trailing comment) only, otherwise the widened text (the blank-line run carried too).
  Only on both steps' success are `self.text`/`self.nodes` updated.
  `copy`/`cut` (M8) are
  plain `Session` methods, not Intents — `dispatch`'s `Result<(), Refusal>` has nowhere to carry
  returned text — `copy` slices the target's own `Node.span` out of `self.text` (read-only,
  Node-only, no Extent — unchanged by M9/M10/M18: §Extent has copy act on the Node alone), `cut`
  is `delete_node`, refused under the same rules, and returns what `Session::extent` says goes with
  the Node: its leading comments and its Trailing comment, without the blank lines (M29).
  `trailing_comment` (M17) is the same kind of plain, read-only method: `target`'s own Trailing
  comment's content, found via `edit::locate`/`children_at` to reach its sibling list and
  `edit::is_trailing_comment` to check the Node right after it, or `None`.
  `Paste` needs no new
  mechanism: it is `InsertNode` (M4) under a different name — splicing caller-given text at a
  position and reparsing is exactly what un-Remark and Paste both call "parse a fragment in the
  target context". `Session` keeps a `next_id` counter, seeded at `load`, that only ever grows.
  `dispatch` returns `Result<(), Refusal>`; `serialize` returns the live text reflecting every
  committed edit. A `Refusal`'s message is shown to the user as it is, so it says what to type
  instead and gives no place in the file: names go through `xml::is_name`, and an insert or
  un-**Remark** through `xml::content_error` on the typed text alone.
  `Search`, `NextMatch`, `PreviousMatch` and `ToggleComments` (M25) are view state: no undo step.
  Hidden **Comments** have no row; an edit that ends on one with a row shows them again
  (`show_selected_comment`). `ToggleFilter` draws from `view::Filter` instead: its own open and
  closed state, dropped at the end, and the Elements opened to show all their children (`whole`).
  `Found` also tells whether the **Filter** shows a Node or one inside it. `Search::kept` holds what
  was edited or added since; `Session::shown_from` moves the selection on to the next **Match** when
  the **Filter** hides it.
- `examples/smoke.rs`: a manual smoke-test binary, not a host — loads a file from argv and prints
  its rows with their fold marks, plus a round-trip check.

## tagy-tui

Uses only the public **Session** interface and keeps no copy of document state.

- `src/main.rs`: arguments, opening, the event loop. Everything that can fail before the screen
  starts prints to stderr and exits 1; without a terminal that includes the first error of a file
  that is not well-formed. Asks before opening more than 50 MB. Turns bracketed paste
  on, so that a pasted line break does not act as `Enter`, and off again also after a panic. When a check is
  due and no event comes for `REST` (300 ms), `run` calls `App::check` before it waits on, not during a drag.
  `set_mouse` asks for presses, releases, drags and the wheel (modes 1000, 1002, 1006; on Windows the console's own
  functions) while `App::mouse` is set, and turns them off on leaving and after a panic. After a press `run` draws
  before it reads the next event.
- `src/file.rs` `resource` answers a **Resource request**: only a file, of at most 16 MB. `App::check` does so until there
  is none. `Session::open` gets the path as it was given, so a DTD is looked for beside the file.
- `src/state.rs`: what is kept between runs, the width and visibility of the **Detail panel**, as `key=value` lines. The
  place comes from `XDG_STATE_HOME`, `LOCALAPPDATA` or `HOME`; a file that cannot be read or written is left alone. `App`
  writes it when the user changes one of the two, not when `Tab` shows the panel.
- `src/style.rs`: `style_of` — what `.editorconfig` says about a file, as a `FormatStyle`. `File::load` gives
  it to the **Session**.
- `src/file.rs`: `File` — reads and writes bytes; what they mean is the core's. `save` writes a temporary
  file beside the target and renames it over; permissions and a symbolic link stay, a read-only file
  is refused, and a file another program changed is `SaveError::Changed`.
- `src/text.rs`: `Texts` — every text of the screen and the command line, one table for each language.
  `main.rs` chooses it (`--lang`, then `LC_ALL`, `LC_MESSAGES`, `LANG`, then English) and hands it on.
- `src/field.rs`: `Field` — the box the user types in, around `ratatui-textarea`: a `Target` (what the
  text becomes), the keys, line endings, and the **Intent** to send. A refusal leaves it open.
  `Target::Search` is the search bar: the only one in the tree's title row, sent on every key.
- `src/mouse.rs`: `App::on_mouse`, a part of `app`. `ui::draw` leaves in `App::hits` what is where (`Hit`), the last
  one winning; a `Hit` names a Node, a part or a key, not a row, which may move before the press is handled. A press
  first saves or closes an open field. The wheel moves only the view under the pointer; `App::scrolled` then keeps it
  away from the selection, caret or chosen **Problem** until a key. A drag of the divider moves it once for all events
  that have come (`apply_drag`).
- `src/raw.rs`: the **Raw pane**'s caret movement, text selection and keys. `Raw::on_key` turns a key
  into an `Action`; the text stays in the **Session**, asked for by the line (`Session::raw_line`).
  `cells` says what each character looks like and in which column; plain ASCII lines skip it.
- `src/app.rs`: `App` — the **Session**, its last **Snapshot**, scroll offsets, focus, panel shown,
  the chosen line of the **Detail panel**, what was copied, and the open `Field`, `Question` or
  list of keys — and `on_key`. The **Problems list** (M31) is a third focus, `Focus::Problems`, and its entries are taken
  for the window only; choosing one checks first when a check is due, so an entry never names a Node that is gone. Every
  edit is one **Intent**, then one new **Snapshot**. The held **Snapshot** covers the window and one page on each side, so a move of up
  to a page needs one new **Snapshot**. `Then` is what follows an Apply: the tree or a save. While a
  **Repair** waits (`Snapshot::repair`), `Then` waits too, and a save only sets it: nothing reaches
  the disk before the answer.
- `src/ui.rs`: `areas` (layout from the window size, `None` when too small; the **Problems list** takes at most a third
  of the rows, or all of them in a low window while it has the focus), `detail_view` (the
  **Detail panel** as wrapped lines, and which `Part` each belongs to), drawing, cutting and
  wrapping by display width. `fit_places` also tells where the found
  letters are after cutting. `draw_repair` takes the whole screen; a line of it is scrolled sideways
  on its own when its change would be out of the window.

## tagy-ffi

`src/lib.rs`: `Session`, a wrapper without rules. Its functions take an **Intent** and give a
**Snapshot** as JavaScript objects.

- **Places:** the core counts bytes, JavaScript UTF-16 units. Ranges in a `text` are converted; a place
  in the **Raw pane** is a line and a column. So `EditBuffer` and `MoveCaret` have functions of their
  own, `editBuffer` and `moveCaret`: through `dispatch` they would take bytes.
- **Answers:** a `Refusal` is returned; what is thrown is a failure, except that `open` throws the name
  of a `LoadError`.
- `wire` names every field of the core's `Snapshot` and `RawPane`, so a new one does not compile until
  it is handled.

## web

- `build.ts`: the only way to build. `wasm-pack` (into `crates/tagy-ffi/pkg/`), `esbuild`, and Tailwind
  with the design system's tokens (`design/system/tokens.ts`); output in `web/dist/`.
  The script, the styles, the core and the icon have a name made from their content, and `index.html` names them,
  so the files of two builds never mix. The files of older builds are removed last. `CORE` (the name of the core),
  `FILES` (the file names that open, by type, from the core) and `BUILD` (date and commit, `+` for changes after it) are
  put into the script.
  When `app.js` does not come, as during a change of builds, the script written in `index.html` loads the page
  again after 1, 2 and 4 seconds; only then does the page say that it could not be loaded.
- `dist/_headers`: what is sent with every file, written by `build.ts` in the form Cloudflare reads. Its policy
  lets the page load from and send to its own server only. Firefox reports each refusal as an error of the
  page, so the tests notice when the page needs something that is not allowed.
  The page itself also has `no-transform`, or Cloudflare adds a script of its own; the other files do not, because
  it turns off compression.
- `cf-build.sh`: the same build on Cloudflare's machine, which has no Rust, `wasm-pack` or Deno
  ([The public page](development.md#the-public-page)).
- `src/worker.ts`: the service worker, built to `sw.js` with the names of the files (`FILES`) and a hash of all
  of them (`BUILD_ID`). It keeps one whole build on the device. The page is asked from the network first and the
  kept one opens after 3 seconds or without an answer; the other files come from the device. A build is kept only when
  all of its files have come, and an open page is never changed. Files are read one after another: Chrome
  stops when several answers wait unread.
- `icons.ts` draws `icons/*.png` from the design system's `AppIcon`, in Chrome. They are in the repository, because
  the build needs no browser. `build.ts` writes the manifest that names them.
- `src/types.ts`: the shapes of **Intent** and **Snapshot**, written by hand.
- `src/core.ts`: starting the core, opening a file, and the type of a `Session`. Nothing else imports
  `pkg/`.
- `src/app.ts`: the window and what can be done. It holds the last **Snapshot** and redraws from a new
  one after each **Intent**; while something is opened, saved or asked, nothing else starts. A failure
  of the core or the page ends in one dialog that offers a copy of unsaved changes, when the core can
  still give them.
- `src/tree.ts`: the **Document tree**. It draws the rows in the window and a page around them, and asks
  for others only when these run out. Its element is at most 15 million pixels high, because Firefox
  stops drawing above 16 million; beyond that the scroll bar is scaled.
- `src/drag.ts`: Nodes dragged with a mouse or pen (M36): the press, the scrolling at an edge, the row that opens after
  600 ms, the label at the pointer. It asks `dropAt` when the pointer comes to another place, `tree.ts` draws the line or
  frame, and the release sends `MoveTo`. While it lasts, every key but `Escape` does nothing, no check starts, and
  `Tree.stays` keeps the tree from scrolling to the selected row. Opening a row ends a selection of several, so
  `restore` selects them again.
- `src/problems.ts`: the **Problems list** (M31), drawn for its window only and scaled like the tree. `app.ts` counts
  the 300 ms (`REST`) before `check`, not during a press, and checks at once when the list is opened or an entry is
  chosen while a check is due. `check` leaves the **Detail panel** as it is, so that marked text stays marked. The list
  and the number are not shown with the text; on a phone the list takes the place of the **Detail panel**, and a
  field that is typed in takes that of the list. A message that the list cuts is whole in the bottom row, unless that
  says something else. `check` answers each **Resource request** with `NoFiles`: a page has only the opened file. An entry with a **Lint fix**
  has **Fix** at its end (M34); by a click there or `m`, `fixProblem` checks again first when a check is due, and does
  nothing when the entry is then of another **Node**.
- `src/files.ts`: opening and saving, XML, HTML and Markdown. With a handle (Chromium, and only over https or on the same
  computer) the file itself is written, after comparing its time and size; else Save is a download.
  `launched` gives the file that an installed tagy was started with, from the file manager (Chromium only).
- `src/field.ts`: the one box that is typed in, in the **Detail panel**. A press elsewhere keeps what
  is typed; when the core refuses it, the field stays and the press does nothing more. While it is
  open the panel is not drawn again, or an input method would lose its letters. A text field knows
  only `\n`, so line ends outside the changed part are taken from the text before.
- `src/raw.ts`: the **Raw pane**, in CodeMirror, and the only place that knows it
  ([ADR 0002](../adr/0002-codemirror-in-the-raw-pane.md)). It sends each change to the core and shows
  what the core says about the lines in the window. `src/colors.ts` has the look of each **Syntax color**.
- `src/repair.ts`: a **Repair**. In `app.ts`, `apply` waits for its answer, so that a save goes on
  after it.
- `src/menu.ts`: the menus. An entry and its key do the same, by one table in `app.ts` (`NODE`).
- `src/keys.ts` (which key does what), `src/dialog.ts` (questions, and the **Keys** window with the build), `src/detail.ts` (**Detail panel**),
  `src/strings.ts` (every text in each language, and which one: chosen in the **Keys** window and kept in
  `localStorage`, then the browser's, then English), `src/dom.ts` (elements and buttons).
- A text that stays on the page is given to `dom.ts` as a function, and `rewrite` asks it again in a new
  language. `Session.setLanguage` does the same for the reasons of the core. Nothing is loaded again.
- `serve.ts`: serves `dist/` on all interfaces, port 3380, never cached, with the headers of `dist/_headers`. All addresses in the page are
  relative and any host name is answered, so it works behind a proxy.

## Testing

- `tests/roundtrip.rs`: Session-seam integration tests (load, dispatch, snapshot, serialize) —
  the pattern every later test should follow (per the O1 spec's Testing Decisions: "a good test
  drives the Session only").
- `tests/search.rs`: search, **Filter** and hidden **Comments**, also in a random sequence of edits.
- `tests/intents.rs`: Session-seam integration tests for M2-M7's fourteen mutating Intents, M8's
  `copy`/`cut` plain methods, and M11's `MoveTo` — one success and one refusal path per
  Intent/method, a hand-rolled "changed only the targeted span" byte-diff check per content-only
  success case, and for `InsertNode`/`DeleteNode`/`Wrap`/`Unwrap`/`Remark`/`Unremark`/`Move`/
  `MoveTo` an "every untouched
  Node kept its id, every new/restored/moved Node got a fresh id or kept its own, as the Intent
  requires" check instead, since those change Node count or order. `Remark`'s contiguity
  validation and `Move`'s neighbor search each get their own refusal tests (different parents/a
  gap between targets; no visible neighbor in that direction); `cut` additionally checks the
  document is left unchanged by a refused `delete_node` half. M9 adds `DeleteNode`/`Cut` tests
  for a genuine multi-blank-line run (confirms it is gone, not just left for the next merge, and
  that `cut`'s own *returned* text still excludes it) plus the two no-op edge cases (no following
  sibling at all; the following sibling exists but isn't hidden whitespace). M10 adds the same
  shape of tests for a leading comment (and a stack of them) directly above a target, a blank
  line that breaks the attachment, a Comment that follows the target instead (never swept), and
  both Extent pieces removed together in one delete. M11 adds `MoveTo` tests: Before/After/Inside
  into a different parent (one case carrying a nested child, confirming the whole subtree keeps
  its ids), a non-adjacent same-parent reorder, and refusals for a nonexistent moved or target
  id, moving a Node to itself or into its own descendant, `Inside` a self-closing Element, and
  moving the document's only root Element. M12 adds `MoveTo` tests for its own best-effort
  Trailing-blank-line carry: carrying the run via `Before`/`After`/`Inside` into another parent
  when the destination doesn't collide, dropping it (not refusing the move) when `After` a
  target whose own next sibling is already hidden whitespace, and a no-run regression confirming
  `widen_for_trailing_blank` leaves an ordinary one-line separator untouched. M13 adds `MoveTo`
  tests for its own always-carried leading-comments carry: one comment and a stack of two,
  keeping each comment's own id; both leading comments and a trailing blank-line run carried
  together in one move; inserting at a destination parent's very front; and a no-leading-comment
  regression confirming `widen_for_leading_comments` leaves a non-Comment preceding sibling
  untouched. M14 adds `mv` (`Move`'s own Up/Down) tests for its own Trailing-blank-lines carry:
  the swap's larger-index endpoint (`hi`) carrying its own run forward past an ordinary
  separator (merging into it) and with no separator to merge into (standing alone, fresh id); a
  Down move confirming it is always `hi`, not the Intent's own `target`, that carries its own
  run; a blank run sitting strictly *between* the swapped pair staying put, deliberately not
  redistributed; and a no-run regression confirming this is byte-for-byte M7's own plain swap.
  M15 adds `mv` tests for its own leading-comments carry: `Up` no longer swapping with the
  target's own leading comment (carrying it along instead); `Down` no longer detaching a
  different Node's own leading comment from its real, forward-attached owner; a standalone
  comment with a blank line on both sides still swapping as an ordinary visible sibling, same as
  before M15; and a no-comment regression confirming this is byte-for-byte M14's own swap. M16
  adds `tests/intents.rs` cases for `view.rs`'s own hidden-whitespace row-hiding (line-break
  indentation gets no row; a same-line single space and a whitespace-only CDATA both keep their
  own row) plus a `Remark` regression confirming a hidden-whitespace gap between named targets is
  now tolerated — rewriting the prior gap-refusal test (which had relied on exactly that gap) to
  skip a real sibling Node instead, still refused. M17 adds cases for `view.rs`'s own
  Trailing-comment row-hiding and `Session::trailing_comment`: a Comment directly adjacent to a
  Node, or after a space on its line, gets no row and resolves through
  `trailing_comment`; a Comment on its own next line still gets a row and resolves to `None`; a
  Comment first in its sibling list is never Trailing. Three pre-existing `MoveTo` leading-
  comment tests were adjusted: a comment carried to sit directly after an unrelated Node with no
  separator at all is now that Node's own Trailing comment (no row, `copy` still resolves its
  stable id) — a real interaction this plan's "no separator at all" rule produces, not a bug.
  M18 adds `tests/intents.rs` cases for `delete_node`'s own Trailing-comment sweep: a direct
  Trailing comment goes with its target; a Trailing comment plus a Trailing-blank-lines run
  right after it both go; a comment on its own next line, or another Node's own leading
  comment, are both left standing; `cut` returns the comments it takes out (M29). One pre-existing M9 test (a Comment directly
  after a deleted target, no separator) was renamed and its expectation flipped: that comment is
  now the target's own Trailing comment and goes with it, a real interaction this plan's sweep
  produces, not a bug.
  M19 adds `MoveTo` tests for its own always-carried Trailing-comment carry, mirroring M18's
  `delete_node` sweep and M13's leading-comments shape: `Before`/`After`/`Inside` into another
  parent, carrying a direct Trailing comment; the comment plus a Trailing-blank-lines run right
  after it carried together, in Extent's own order; the comment kept while only the blank-line
  run is dropped (not refusing the move) when `After` a target whose own next sibling is already
  hidden whitespace; and a no-Trailing-comment regression confirming
  `widen_for_trailing_comment` leaves a plain Text next sibling untouched. M20 adds `mv` tests
  for its own Trailing-comment carry, the trailing-side mirror of M15: `Down` no longer
  swapping with `target`'s own Trailing comment (carrying it along instead); `Up` no longer
  detaching a different Node's own Trailing comment from its real, backward-attached owner;
  both swap endpoints carrying their own Trailing comment at once; and a no-comment regression
  confirming this is byte-for-byte M15's own swap.
- `tests/move_to.rs`: `MoveTo` (M36): where the lines go, and that nothing outside the two places changes.
- `tests/snapshot.rs`: Session-seam tests for the M21 Snapshot — fold state, selection, Breadcrumb,
  Detail panel content.
- `tests/editing.rs`: Session-seam tests for M22 — undo and redo of every Intent, selection,
  whitespace, Attributes, and long random edit sequences from fixed seeds.
- `tests/html.rs`: HTML — the tree, what is refused and why, and random edits and typing from fixed seeds, on a page and
  on pieces that hardly fit together. More seeds were run once by hand (M34 plan, Results).
- `tests/markdown.rs`: Markdown — each kind of edit, refused ones too, and random edits and typing from fixed seeds;
  `SEEDS=20000` runs more of them.
- `tests/format.rs`: **Format** — each rule, and generated documents: only white space changes, IDs stay, a
  second time changes nothing.
- `tests/lint.rs`: **Lint** — the rule, when a check is due, the marks, the entries. An ignored test times 10 MB.
- `tests/validate.rs`: **Validate** — each file of a DTD is asked for once. The ignored ones: the
  W3C files, with a list of the invalid ones in which nothing is found and why, and the times for 10 MB.
  `src/dtd/tests.rs` has the reading itself.
- `tests/raw.rs`: the **Raw pane** — typing, undo, ids, the caret's Node, and random changes of the
  text, each compared with a new load in a debug build.
- `tests/colors.rs`: the **Syntax colors** of the **Raw pane** in each format, and random changes, each compared with a new
  pass in a debug build. An ignored test times 10 MB.
- `tests/repair.rs`: every error with its fix, the rows, accepting and declining, and that every
  proposal parses, for thousands of broken texts; the W3C ones with `--include-ignored`.
- `tests/siblings.rs`: every list of up to four siblings, with every structural Intent on every row,
  undone and redone; an ignored test does five (M24).
- `tests/wire.rs`: every **Intent** and every kind of **Snapshot** survives JSON and back.
- `tests/no_fs_gate.rs`: fails if `tagy-core`'s runtime code uses `std::fs`, `std::process`, or
  `std::env`.
- Unit tests under `src/syntax/`, `src/tree/project.rs`, and `src/tree/view.rs` cover parser
  round-tripping and tree/view-layer behavior below the Session seam.
- `crates/tagy-tui`: unit tests press keys on an `App` and draw on ratatui's in-memory
  `TestBackend`; `tests/cli.rs` runs the built `tagy` for every message printed before the screen
  starts. Ignored tests time keys on a 10 MB file, in the tree, in the **Problems list** and in the **Raw pane**, and the
  mouse. Mouse tests find their cells in the hit map of a drawn frame.
- `web/tests/core_test.ts`: drives the built wasm through every **Intent**, with characters of two
  UTF-16 units, and compares random typing with a JavaScript string. It also fails when `types.ts` and
  the core differ in an **Intent** or in a field of a **Snapshot** or a **Problem**.
- `web/tests/browser_test.ts`: the built page in the installed Chrome and Firefox, headless, with real
  keys and clicks. The browser's own windows (choosing a file, allowing to write to it) cannot be
  driven, so writing is tested with a file in Chrome's own storage.
- `web/tests/strings_test.ts`: every text of the page differs between the languages and names the same things.
- `web/tests/speed.ts`: `deno task speed`, not part of the tests. It times each kind of action with 10 MB of XML,
  of HTML and of Markdown in both browsers, from the key or click to the drawn window, and fails when a median is above the
  goals of the spec.
