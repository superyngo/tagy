# Changelog

## [Unreleased]

### 2026-12-30

- docs: the owner found the syntax colors clear in their own terminal (O76)
- docs: syntax colors are done; colors by meaning are a wish of their own (O76, O77)
- feat(tui): colors by syntax in the tree and in the text, from the colors of the terminal (O76)
- feat(web): colors by syntax in the tree and in the text; comments are brighter (O76)
- docs: update to repo-guides 5.13.0 (instructions v10: the pins name the pace the owner may set, `conduct.pace`; no new MUST; new SHOULD `docs.working-preferences`, `conduct.pace`)
- feat(core): a line of the Raw pane tells its syntax colors too, also while the text does not parse (O76)
- feat(core): a row of the tree tells which part is a tag, a name, a value or a mark (O76)
- docs(design): plan for syntax colors, and three palettes to choose from, for approval (O76)
- feat(tui,web): a click on the name of an Attribute edits it, in its own place; a new one is typed there too (O75)
- docs(design): draw the name of an Attribute edited in its place, for approval (O75)
- feat(core): close all, and close one level, also close the Elements at the top (O74)
- docs: plan for close all and the names of Attributes; push O74, O75 and O76 when each is done

- docs: record three wishes for the interface: close all, names of Attributes, syntax colors (O74, O75, O76)

### 2026-12-29

- docs: update to repo-guides 5.11.0 (version stamps only; no new MUST, no template hunk applies; new SHOULD `conduct.route-work`)

### 2026-12-27

- docs: plan the check against an XSD, and put it off (O70)

### 2026-12-26

- docs: update to repo-guides 5.7.1 (version stamps only; `docs.rewrite-compare` and `docs.adapted-source` apply to later changes)
- test: time a drag on 10 MB, and close the drag of a Node (O66)
- feat(web): drag a Node to another place with the mouse, also into another parent and several at once (O66)
- docs(design): the page for dragging a Node, approved (O66)
- docs: update to repo-guides 5.6.1 (instructions v9): facts about the host or another repo are found through the host index
- feat(core): tell where dragged Nodes would go, with drop_at (O66)
- fix(core): a Markdown list item can be moved into another item and out of its list (O66)
- docs: a session start reads the latest changelog days and the open backlog only, and older Done rows are in `BACKLOG-done.md`
- feat(core): MoveTo takes all selected Nodes, and is refused under the Filter (O66)
- feat(tui): the mouse works in the terminal (O37)
- feat(tui): keep the width and visibility of the Detail panel (O38)
- docs: update to repo-guides 5.5.0; `CONTEXT.md` lists the design skills this repo follows, their checked versions still unknown
- feat(core): a Node can be moved into an Element of one tag (O66)
- fix(core): a moved Node gets its own line and indentation, and leaves comments with their Nodes (O66)
- refactor(core): Move gives every Node its ID by where it lands (O50)
- docs: plan the mouse in the terminal, and the drag of a Node on the web page (O37, O38, O50, O66)
- perf(tui): a key far into a long line of Chinese or Japanese is fast (O52)
- fix(web): a tighter top row on a phone, with room for the file name (O69)
- fix(web): the page loads again by itself when its script does not come (O67)
- test: the scripts find and use an Element of the page at once (O72)
- docs: the owner's phone opens `.md` files on the public page (O64)
- docs: record the accepted times of Markdown, and the check on a phone that is left (O64)

### 2026-12-25

- perf: time Markdown too, check headings faster, and close Markdown (O64 task 8)
- feat: the web page opens Markdown and shows the text of closed rows (O64 task 7)
- feat(tui): open Markdown, show the text of closed rows, and add `info` and `title` (O64 task 6)
- design: the text of closed rows in Markdown (O64 task 5)
- feat(core): check headings and links of Markdown, and fix a skipped level (O64 task 4)
- feat(core): insert, delete, move, wrap and remark in Markdown (O64 task 3)
- feat(core): change text, Attributes, Comments and Declarations of Markdown (O64 task 2)
- feat(core): parse Markdown into the Document tree, not reachable from a host yet (O64 task 1)
- docs: re-pin to repo-guides 5.4.0 (instructions v8): the `conduct.approve-change` pin exempts the in-repo records `conduct.record-now` requires; no new MUST, no hunk skipped
- docs: plan Markdown (O64)
- docs: the owner accepts the times of formatting a whole HTML file (O63)
- perf: time HTML too, undo without parsing twice, and close HTML (O63 task 8)
- feat: the web page opens HTML, and fixes a Problem by a click or `m` (O63 task 7)
- design: two places for the button of a Lint fix (O63 task 6)
- feat(tui): open HTML, and fix a Problem with `m` (O63 task 5)
- feat(core): check HTML, and fix tags that differ in case (O63 task 4)
- feat(core): format HTML without adding a space a reader sees (O63 task 3)
- feat(core): edit HTML, and refuse what would change other Nodes (O63 task 2)
- feat(core): parse HTML into the Document tree, not reachable from a host yet (O63 task 1)
- docs: plan HTML (O63)
- docs: close Validate for DTDs (O62) and the kept rows (O71)
- perf: keep the list of rows between Snapshots (kept rows plan, task 1)
- docs: plan to keep the list of rows between Snapshots (O71)
- docs: note what differs from the Validate spec, the times in the browsers, and XSD as its own item (Validate plan, task 6)
- feat: the web page marks what does not fit the DTD of a file (Validate plan, task 5)
- docs: draw errors on the web page, with two ways for a long message to choose from (Validate plan, task 4)
- feat: the terminal reads the DTD of a file and marks what does not fit (Validate plan, task 3)
- feat: check a document against its DTD in the core (Validate plan, task 2)
- feat: read the DTD of a document in the core, and ask the host for its files (Validate plan, task 1)
- docs: draft plan for Validate against a DTD (O62)
- docs: Lint is complete for XML (O61); the rules for HTML and Markdown go to O63 and O64 (Lint plan, task 5)
- feat: the web page marks Problems, counts them and lists them by `p` or a click (Lint plan, task 4)
- docs: draw Problems on the web page, with two places for their number to choose from (Lint plan, task 3)
- feat: the terminal marks Problems, counts them and lists them by `p` (Lint plan, task 2)
- feat: Lint in the core: IDs that more than one Element has, as Problems (Lint plan, task 1)
- docs: draft plan for Lint and the Problems list (O61)
- docs: Format is complete for XML (O60), with its times in the browsers for a 10 MB file (Format plan, task 6)
- feat: format the document by a button or `F`, and the selected Nodes by their menu or `=`, on the web page (Format plan, task 5)
- docs: draw Format on the web page, with three places to choose from (Format plan, task 4)
- feat: format the document by `F` and the selected Nodes by `=` in the terminal (Format plan, task 3)

### 2026-12-24

- feat: Format in the style of `.editorconfig`, read by the terminal (Format plan, task 2)
- feat: Format in the core: one child per line, indented as the file is (Format plan, task 1)
- docs: plan Format (O60)
- docs: the XML editing is complete (O44, O65), with the time of edits of a whole 10 MB file (XML editing plan, task 8)
- feat: add an Attribute to a text, which gets a tag first (XML editing plan, task 7)
- feat: select several Nodes side by side, to cut, copy, delete, wrap or remark them together (XML editing plan, task 6)
- feat: cut a Node with its comments, by `X`, the menu or `Cmd+X` (XML editing plan, task 5)
- feat: a text of only white space shows signs instead of an empty row (XML editing plan, task 4)
- docs: a visit while a new build goes public can fail once (O67)
- docs: draw several selected Nodes, Cut, and rows of only spaces (XML editing plan, task 4)
- feat: all spaces inside `xml:space="preserve"` have a row, and no edit changes them (O65, XML editing plan, task 3)
- feat: Wrap, Unwrap and insert leave tidy lines; an insert goes inside `<a/>` (O44, XML editing plan, task 2)
- feat: `.svg`, `.xsd`, `.rss`, `.plist` and other XML files open, in both hosts (O65, XML editing plan, task 1)
- docs: draft plan to complete the XML editing (O44, O65)
- docs: put off the desktop app; list the specified features that are not built yet (O32, O60-O65)
- feat: open and close the whole tree, or one level, on the web page; two buttons in the title row (O59)
- feat: open and close the whole tree, or one level, with `9` `0` `1` `2` in the terminal (O59)
- docs: draft plan to open and close the whole tree, or one level (O59)
- docs: the public web plan is done; close O53
- docs: how to use, install and publish the web page; close O56, O57 and O58 (public web plan, task 5)
- fix: Cloudflare may not add its own script to the public page (O56)
- docs: a push does not start a build at Cloudflare yet (O58)
- docs: the web page is public at tagy.turkeyang.net (public web plan, task 4)
- build: publish the web page at tagy.turkeyang.net from each push to main, through Cloudflare (public web plan, task 4)
- feat: the web page works without a network, can be installed, and opens .xml from the file manager (public web plan, task 3)
- feat: the web page reaches only its own server, names its files by content, and says which build it is (public web plan, task 2)
- docs: draw the app icon and the build line of the Keys window (public web plan, task 1)
- docs: draft the plan for the public web page, installed and offline (O53)
- docs: tagy in Traditional Chinese is done (O39)
- feat: the web page in Traditional Chinese, chosen in the Keys window or by the browser (Chinese plan, task 3)
- feat: `tagy-tui` in Traditional Chinese, chosen by `--lang` or the system (Chinese plan, task 2)
- feat: the core tells its reasons in English or Traditional Chinese (Chinese plan, task 1)
- docs: plan for tagy in Traditional Chinese (O39)
- docs: the spec index says Approved for the document-tree spec, as the spec does (O35)
- fix: a file with its extension in upper case opens (O36); close O34
- docs: tagy in the browser is done (O31)
- perf: the web page is timed on 10 MB, and Apply, undo and search take less time (web plan, task 7)
- feat: the web page shows the text and repairs broken files (web plan, task 6)
- fix: a delete leaves the line ending of the line before alone (O55)
- docs: why a delete changes the line ending of the line before (O55)
- feat: the web page edits — fields, menus, keys, clipboard (web plan, task 5)
- docs: the web page is reachable by HTTPS on the tailnet and through realme (O54)
- feat: the web page opens, shows, searches and saves a file (web plan, task 4)
- feat: the core runs in the browser — tagy-ffi and the web build (web plan, task 3)
- feat: the core reads and writes a file's bytes and can send its types to another language (web plan, task 2)
- docs: draw the web pages — window, start page, menus, questions, focus (web plan, task 1)

### 2026-12-23

- docs: draft the web plan (tagy-core M27, tagy-ffi, web 1)
- fix: applying text takes under 50 ms on a 10 MB file; close O30
- feat: tagy-tui opens files that are not well-formed and proposes a Repair
- feat: tagy-tui shows and edits the file as text — `x` opens the Raw pane
- feat: propose a repair for a file that is not well-formed, in the core — `tagy` itself still prints the first error, until its screen is there
- feat: edit the document as text in the core — the Raw pane's buffer, Apply and Cancel, and the Node at the caret
- fix: refuse nesting deeper than 1000 levels instead of crashing; close O51 — a very deep file, or one with many unclosed tags, overflowed the stack
- docs: draft the Raw pane and Repair plan (tagy-core M26, tagy-tui 4) — records a crash on deep nesting (O51)
- fix: moving among equal comments keeps every ID; close O49 — two hidden whitespace Nodes could get the same ID, and a debug build stopped; the text was right. Records that `Move` could set all IDs itself (O50)
- feat: finish search, filter and hidden Comments; close O29 — task 4: checked in a real terminal; the speed test covers typing, stepping, filtering, and edits during a search, all under 50 ms on 10 MB
- feat: tagy-tui searches, filters and hides Comments — task 3: `/` opens a search bar in the tree's title row, `n` and `N` step through the matches, `f` filters, `C` hides or shows all Comments, `esc` ends the search
- feat: filter the tree in the core — M25, task 2: only Matches and their ancestors; a Match opens to everything in it, edited Nodes stay shown, and ending it gives the tree back; records that moving equal comments can repeat a hidden ID (O49)
- feat: search and hide Comments in the core — M25, task 1: finds a text in every row and Trailing comment, steps through the Matches, and hides all Comments; an edit searches again only what it changed
- docs: draft the search and filter plan (tagy-core M25, tagy-tui 3)
- fix: edit an emptied comment or CDATA text; refuse blank text beside the root — typing into an emptied comment was refused with "expected the root element"; `MoveTo` panicked (O47, O48)
- perf: remember where the selected Node is; close O33 — an edit, delete or undo on 10 MB shows in 20-39 ms, about 400 ms before; the speed test now fails at 50 ms
- perf: parse only the edited part for structural edits — insert, delete, move, wrap, unwrap, remark and their undo; a child of the root no longer costs the whole file (O33)
- perf: parse only the edited part for content edits — text, comments, declarations, tags and Attributes, and their undo; an edit changes the tree in place (O33). Records that an empty comment cannot be edited (O48)
- test: check the tree against its text after every edit — debug builds only; and a test of every small list of siblings, which found a panic in `MoveTo` (O47)
- docs: draft tagy-core M24 plan (fast edits on large files) — an edit parses only the Nodes it touches; a prototype takes 7-9 ms on 10 MB before the Snapshot (O33)
- feat: finish tagy-tui 2 (edit and save); close O40 — checked in a real terminal; the speed check also times edits (about 0.4 s on 10 MB, O33); a move that would join two texts says so instead of naming an internal check
- feat: tagy-tui changes the structure — tagy-tui 2, task 3: in the tree, insert (after, inside, before), delete, move, wrap, unwrap, turn into a comment and back, copy (also to the system clipboard) and insert the copy; `?` lists every key
- feat: tagy-tui edits values and saves — tagy-tui 2, task 2: `enter` edits a tag, text, Comment, Declaration, Attribute or Trailing comment in the Detail panel; Attributes are added, renamed and deleted; `z` and `y` undo and redo; `w` saves without risking the old file; unsaved changes and changes by another program are asked about
- feat: tagy-core refusals say what to type; a Trailing comment has an ID — tagy-tui 2, task 1: `a < b` in text answers `write < as &lt;` instead of a parser message with a byte offset; `Detail::trailing_comment` gives the ID to edit or delete it with, and deleting it no longer leaves a space behind
- docs: draft tagy-tui 2 plan (edit and save) — keys, screens, saving, and the refusals a user meets when typing; O44 notes that cut then paste loses comments
- feat: tagy-core M23 — a Trailing comment after a space belongs to its Node; close O46 — `<a/> <!--c-->` shows `c` in the Detail panel of `a`, and delete, cut and move take it along; a second comment on the line, invisible before, has its own row; a comment right after an open tag no longer goes with the Node on the next line
- docs: draft tagy-core M23 plan (a Trailing comment after a space)
- fix: a Trailing comment stays with its Node; close O45 — deleting the Node on the next line no longer deletes the comment, and moving either Node, or a leading comment past its own Node, no longer panics
- feat: tagy-core M22 — undo, redo, and edits that are safe to save; close O28, O42, O43, open O45, O46 — every edit is one undo step that restores text, IDs and selection; `Snapshot` tells `can_undo`, `can_redo`, `unsaved`; the selection always lands on a visible row; inserts get their own indented line, deletes take whole lines, Attribute edits leave the other Attributes alone
- fix: content edits after a structural edit; close O41 — `edit::apply` compared freshly numbered IDs with the live ones, so after any insert, delete or move every text, tag, Attribute, Comment and Declaration edit was refused; M22 plan approved
- docs: draft tagy-core M22 plan (undo, redo, safe edits), open O40–O44 — step 3 splits into core (O28) and TUI (O40); diagnosis of O41, content edits refused after any structural edit; awaiting approval before code starts
- feat: tagy-tui 1 — read-only terminal host; close O27, open O37–O39 — `tagy <FILE>` browses an XML file: tree, Detail panel, Breadcrumb, key hints; one region under 60 columns; load errors as `file:line:column`; a question above 50 MB; a key on a 10 MB file draws in under 50 ms. Mouse, panel width and languages are left for later
- docs: restore the frozen O1 spec — M21 had edited two passages after approval; both rules are current behavior in `docs/reference/ARCHITECTURE.md`. The M21 plan's "the spec now says so" no longer holds
- docs: draft tagy-tui 1 plan (read-only terminal host), open O36 — screens as text sketches, keys, opening a file, tasks and checks; O28 notes that saving restores a byte-order mark
- feat: tagy-core M21 — Snapshot for a tree view; close O26 — `ViewRow::fold`; `Snapshot::selection` (row number, Breadcrumb, Detail panel content) replaces `Session::selected`; collapsing an ancestor moves the selection to it; row text built only for the window (10 MB: 25 ms → 13 ms, 20 ms with the last row selected); spec: Trailing comment shows for any Node kind
- docs: open O26–O35, draft tagy-core M21 implementation plan (Snapshot for a tree view) — the seven UI steps as BACKLOG rows, TUI first; `docs/reference/ui-guide.md` added (baseline rules, load-on-demand skill index); awaiting approval before code starts

### 2026-12-17

- docs: re-pin to repo-guides 5.2.0 (5.1.2 nest-only, 5.1.3 work-only, 5.2.0 new SHOULDs conduct.sync-on-touch/conduct.backup-ledger — none apply here): no new MUST, no template change, instructions stays v7
- docs: AGENTS.md §This repo points host-crate work at the `rust-crossplatform-app` skill (the core/host split ADR 0001 takes from confy)

### 2026-12-16

- docs: re-pin to repo-guides 5.1.1 (5.1.0 new SHOULDs docs.backlog-archive/docs.changelog-window/docs.summary-line; 5.1.1 a procedure wording fix): no new MUST, instructions stays v7; BACKLOG Done has ~26 rows (>10, due, not split); changelog oldest day 2026-11-27 within 90 days
- docs: `docs.backlog-archive` applied — BACKLOG Done kept its 10 most recent rows (O16–O25, by each milestone's closing commit date, which match the table's own chronological order); O1–O15 and W11 moved verbatim, order kept, to [docs/plan/BACKLOG-done.md](docs/plan/BACKLOG-done.md); `docs/plan/README.md` now names it

### 2026-12-11

- docs: re-pin to repo-guides 5.0.0 (instructions v7; 5.0.0 changes only the work profile): CONTEXT gains `VCS: git`. Skipped instructions v7 hunks: H1 (work MUST rules in the precedence line), H2/H3 (`VCS: none` readings)

### 2026-12-10
- feat: tagy-core M20 — `Move`'s own `mv` (Up/Down) grows **Extent**-awareness for a target's own **Trailing comment** too, the last of the three Extent pieces for `mv`: found two separate bugs, the trailing-side mirror of M15's own leading-comment bugs — `Down`'s own forward search could land directly on `target`'s own Trailing comment, fixed by widening the search's start past it first (reusing M18's `edit::widen_for_trailing_comment`); `Up`'s own backward search could land on, then detach, a different Node's own Trailing comment from its real owner, fixed by a new `edit::widen_for_preceding_comment` (backward mirror of M15's `widen_for_following_comments`); both swap endpoints then bring their own Trailing comment along — `hi`'s own reuses the same outer widening chain M18/M19 already use, `lo`'s own is reordered within the replacement text, both carried by a new `edit.rs` shape, `move_trailing_comments_shape` (forward mirror of M15's `move_leading_comments_shape`); a swap endpoint having both its own leading chain and its own Trailing comment at once stays a Refusal, not a handled case; close O25
- feat: tagy-core M19 — `MoveTo` grows **Extent**-awareness for a target's own **Trailing comment** too: `move_to`'s own removal step reuses M18's `edit::widen_for_trailing_comment` unchanged, chained ahead of the existing `widen_for_trailing_blank` widen the same way `delete_node` already chains them; the comment, like M13's leading comments, is always carried (a Comment's own markup delimiter can't merge with adjacent Text), keeping its own id via `edit::carry_moved_ids`'s own M13 range generalization, unchanged, just a one-slot-wider captured range; a Trailing blank-line run right after the comment stays M12's own best-effort carry, now chained from the comment's own end instead of the moved Node's; close O24
- docs: open O24 in BACKLOG, draft tagy-core M19 implementation plan (**Extent** for `MoveTo` grows awareness of a target's own **Trailing comment** too, the one piece M12/M13 left for later — always carried, own id kept, same reasoning M13 already used for leading comments; a Trailing blank-line run right after it stays M12's own best-effort carry, reusing M18's `widen_for_trailing_comment` unchanged) — awaiting approval before code starts
- feat: tagy-core M18 — `DeleteNode`/`Cut` grow **Extent**-awareness for a target's own **Trailing comment** too: a new `edit::widen_for_trailing_comment` helper (the same shape as the existing `widen_for_trailing_blank`, one sibling slot forward) swallows it into `delete_node`'s own removal range, reusing M17's `edit::is_trailing_comment`; the existing Trailing-blank-lines widen then re-runs starting from that swallowed comment's own index, matching Extent's own order (Node, Trailing comment, Trailing blank lines); `cut` needed no code change, inheriting through `delete_node` same as M9/M10; found during implementation, not a bug: one pre-existing M9 test exercised exactly this new sweep and its expectation flipped (a Comment directly after a deleted target with no separator now goes with it) — renamed, not reverted; close O23
- docs: open O23 in BACKLOG, draft tagy-core M18 implementation plan (**Extent** for `DeleteNode`/`Cut` grows awareness of a target's own **Trailing comment** too — a new `edit::widen_for_trailing_comment` helper plus one changed `delete_node` call site, reusing M17's `is_trailing_comment` detection; `MoveTo`/`mv` Extent-awareness for it deferred to their own later plans) — awaiting approval before code starts
- feat: tagy-core M17 — **Trailing comment** (spec story 29, §Comments and Remark) exists in tagy-core for the first time: a new `edit::is_trailing_comment` helper (a Comment whose nearest real preceding sibling, skipping any `is_hidden_whitespace` Nodes, has no line break before it), `view.rs`'s own row-hiding for it (mirroring M16's hidden-whitespace shape), and a new read-only `Session::trailing_comment` query method for a host's Detail panel; found during implementation, not a bug: three pre-existing `MoveTo` leading-comment tests carried a comment to sit directly after an unrelated Node with no separator at all, which is now that Node's own Trailing comment too (no row; `copy` still resolves its stable id) — updated those tests to check that, not reverted; Extent-awareness for `DeleteNode`/`Cut`/`MoveTo`/`mv` carrying a Trailing comment along stays later work (M18+); close O22
- docs: open O22 in BACKLOG, draft tagy-core M17 implementation plan (**Trailing comment** — detection, `view.rs` row-hiding, and a minimal `Session::trailing_comment` query surface; Extent-awareness for `DeleteNode`/`Cut`/`MoveTo`/`mv` deferred to M18+) — awaiting approval before code starts
- feat: tagy-core M16 — `view.rs`'s own row-hiding for a hidden-whitespace Text Node (W7) finally wired up: `push` skips a row for any Node `edit::is_hidden_whitespace` flags, reusing the existing content-only check unchanged (`<pre>`/`xml:space="preserve"` exception and Trailing comment stay later work); found during implementation and fixed with owner approval: `Remark`'s own contiguity check required every real sibling in a multi-target run to be explicitly named, including the now-invisible hidden-whitespace ones between them, so every multi-sibling Remark spanning ordinary indentation would have started refusing — relaxed to tolerate an unnamed hidden-whitespace gap, a real-Node gap still refused; close O21
- docs: open O21 in BACKLOG, draft tagy-core M16 implementation plan (`view.rs`'s own row-hiding for a hidden-whitespace Text Node, W7 — `edit::is_hidden_whitespace`'s own doc comment has flagged this as owed since M7; `<pre>`/`xml:space="preserve"` exception and Trailing comment stay deferred) — awaiting approval before code starts
- docs: adopt repo-guides 4.0.0, replacing the frozen repo-docs: `CONTEXT.md` gets `Guide: repo-guides 4.0.0`; `AGENTS.md` is the v6 index pinning the conduct and dev MUST rules — its glossary, docs-language, backlog and Conventional-Commits-plus-changelog lines are dropped as covered by the pins, the profile and `docs.glossary`, `docs.language`, `docs.backlog`, `docs.changelog`; the human-owned `docs/memo/` rule stays as a `## This repo` line (stricter than `docs.memo`: reading only when asked, too); the build and test commands move to [development.md](docs/reference/development.md), indexed in [reference/README.md](docs/reference/README.md); no `Overrides` line, no new ADR; `CLAUDE.md` is `@AGENTS.md`.

### 2026-12-09
- feat: tagy-core M15 — `Move` (Up/Down)'s own `mv` grows Extent-awareness for leading comments too: found two separate bugs, confirmed against the real Session seam before building — the partner search itself could land on a target's own leading comment (`Up`) or land on, then detach, a different Node's own leading comment from its real owner (`Down`); fixed the search first (`Up` widens past the target's own chain via the existing `widen_for_leading_comments`; `Down` resolves a found comment forward to its real owner via a new `widen_for_following_comments`), then gave both swap endpoints their own leading-comment carry — `lo`'s own chain widens the splice's start backward (reusing the existing mechanism), `hi`'s own chain is peeled off the preserved middle's own tail by a new `edit.rs` shape, `move_leading_comments_shape`, each comment keeping its own old id (§Node identity); the rare combination of `hi`'s own trailing blank run and leading-comment chain with nothing left between the two groups stays a safe Refusal, not a handled case; close O20
- docs: open O20 in BACKLOG, draft tagy-core M15 implementation plan (`Move` (Up/Down)'s own `mv` grows Extent-awareness for leading comments too — confirmed two separate bugs today: swaps with its own leading comment on Up, detaches a different Node's leading comment from its real owner on Down; fix needs both a partner-search correction and a new shape so both swap endpoints bring their own comment chain) — awaiting approval before code starts
- feat: tagy-core M14 — `Move` (Up/Down)'s own `mv` grows Extent-awareness for Trailing blank lines: unlike `DeleteNode`/`Cut` (M9) and `MoveTo` (M12), `mv` swaps two Node spans directly, keeping whatever sits strictly between them untouched (M7) — found, confirmed against the real Session seam, that only the swap's larger-index endpoint (`hi`, regardless of whether that is the Intent's own target or its swap partner) can strand a blank-line run with the wrong neighbor after the swap; one new `edit::widen_for_trailing_blank` call on `hi` plus one new `edit.rs` shape, `move_trailing_blank_shape` (merges the captured run into the untouched separator between the swapped pair when one exists, carrying its own old id, or stands alone with a fresh id otherwise); the gap strictly between the two swapped Nodes stays deliberately untouched, same as M7 already does, regardless of its own content; leading comments for `mv`'s own Extent, a separate two-sided design question (the "nearest visible sibling" search already treats a Comment as visible), stay a later plan; close O19
- docs: open O19 in BACKLOG, draft tagy-core M14 implementation plan (`Move` (Up/Down)'s own Extent-awareness for Trailing blank lines — unlike `DeleteNode`/`Cut` (M9) and `MoveTo` (M12), `mv`'s swap only strands a blank-line run on its larger-index endpoint, `hi`; one new `widen_for_trailing_blank` call plus one new `edit.rs` shape; leading comments for `mv` stay a separate, later plan) — awaiting approval before code starts
- docs: agent instruction file is `AGENTS.md`; `CLAUDE.md` is the single line `@AGENTS.md` (repo-guides `docs.instruction-file`, wensdev T11)
- feat: tagy-core M13 — `MoveTo` grows Extent-awareness for leading comments too: `delete_node`'s own M10 backward comment-sweep extracted into a shared helper, `widen_for_leading_comments`, reused by `move_to`'s own removal step; always carried, no collision check needed (unlike M12's best-effort Trailing-blank-lines carry — a Comment's own markup delimiter can't merge with adjacent Text the way a plain-Text tail can), each carried comment keeping its own id (§Node identity) rather than a fresh one; `edit::carry_moved_ids` generalized from a single Node at one position to a contiguous range of old Nodes onto a matching range at one starting index (a pure generalization, M11/M12's own tests unaffected); no new `splice` shape needed; Trailing comment, `mv`'s own Extent-awareness, and re-indentation stay deferred; close O18
- docs: open O18 in BACKLOG, draft tagy-core M13 implementation plan (`MoveTo` grows Extent-awareness for leading comments too, ported from M10's `delete_node` sweep — always carried, no collision path needed unlike M12's Trailing blank lines carry; each carried comment keeps its own id per §Node identity; Trailing comment, `mv`'s own Extent-awareness, and re-indentation all deferred) — awaiting approval before code starts
- feat: tagy-core M12 — `MoveTo` grows Extent-awareness for Trailing blank lines too, best-effort: `delete_node`'s own M9 widening check extracted into a shared helper, `widen_for_trailing_blank`, reused by `move_to`'s own removal step; before inserting, `move_to` checks whether the destination's insert point already has hidden whitespace right after it — dropped (not refused) on collision, carried otherwise; no new `splice` shape needed; `mv`'s own Extent-awareness, leading comments, Trailing comment, and the fully-correct merge-aware shape for the collision case all stay deferred; close O17
- docs: open O17 in BACKLOG, draft tagy-core M12 implementation plan (`MoveTo` grows Extent-awareness for Trailing blank lines, best-effort — carried when the destination isn't already followed by hidden whitespace, dropped not refused on collision; `mv`'s own Extent-awareness, leading comments, Trailing comment, and the fully-correct merge-aware shape for the collision case all deferred) — awaiting approval before code starts
- feat: tagy-core M11 — `MoveTo` Intent repositions a Node before, after, or inside any target Node, anywhere in the tree, not just a same-parent swap (story 53): two sequential internal edits instead of a new dual-parent `splice` shape — `delete_node`'s own removal (Node-only, no Extent), then `insert_position` (a helper extracted from `InsertNode`'s own position-match logic, now shared by both Intents) against the post-removal tree, re-locating the target by id so a same-parent move to a non-adjacent position falls out for free; a new helper, `carry_moved_ids`, swaps the freshly-inserted subtree's brand-new ids for the moved Node's own old ones; refused for a nonexistent moved/target id, moving a Node to itself or into its own descendant, moving the document's only root Element, or `Inside` a self-closing Element; `Move`'s own Extent-awareness stays deferred; close O16
- docs: open O16 in BACKLOG, draft tagy-core M11 implementation plan (`MoveTo` — move a Node before/after/inside any target Node, not just a same-parent swap; two sequential internal edits reusing `DeleteNode`'s removal and `InsertNode`'s placement instead of a new dual-parent `splice` shape; `Move`'s own Extent-awareness deferred) — awaiting approval before code starts
- feat: tagy-core M10 — `DeleteNode`/`Cut` grow Extent-awareness for leading comments too: `delete_node` scans backward through any stack of Comments directly above the target, each attached by an ordinary one-line separator (`trailing_blank_run_len == 0`, a new helper `is_comment` plus M9's own check read the other way), stopping at the first blank line in the chain; no new `splice` shape needed — relaxing `blank_trim_shape`'s one range-length guard was the only `edit.rs` change, since neither it nor `merge_boundary_text` ever cared how large `old_range` was; Trailing comment (needs a parser/projection change, not just a `splice` shape) and `Move`'s own Extent-awareness stay deferred; `copy`'s returned text stays Node-only; close O15
- docs: open O15 in BACKLOG, draft the tagy-core M10 plan (`DeleteNode`/`Cut` grow Extent-awareness for leading comments only; Trailing comment and `Move`'s own Extent-awareness deferred) — awaiting approval before code starts
- feat: tagy-core M9 — `DeleteNode`/`Cut` grow Extent-awareness for Trailing blank lines only: a new `splice` shape, `blank_trim_shape`, swallows a target's own blank-line run from the hidden-whitespace sibling right after it (via a new helper, `trailing_blank_run_len`), absorbing the target's *other* neighbor too when that neighbor is also plain Text and merges in on reparse (found during implementation, mirroring `merge_boundary_text`'s own boundary check); leading comments, Trailing comment, and `Move`'s own Extent-awareness stay deferred; `copy`'s returned text stays Node-only; close O14
- docs: open O14 in BACKLOG, draft the tagy-core M9 plan (`DeleteNode`/`Cut` grow Extent-awareness for Trailing blank lines only; leading comments, Trailing comment, and `Move`'s own Extent-awareness deferred) — awaiting approval before code starts
- feat: tagy-core M8 — `copy`/`cut`, plain `Session` methods (not Intents, since `dispatch`'s `Result<(), Refusal>` has nowhere to carry returned text): `copy` returns a target Node's own source text (read-only, Node-only, no Extent), `cut` is `copy` then the existing `delete_node`; `Paste` shipped no new code — re-reading the spec confirmed it already is `InsertNode` (M4); close O13

### 2026-12-08
- docs: open O13 in BACKLOG, draft the tagy-core M8 plan (`Copy`/`Cut` as plain `Session` methods, not Intents; `Paste` documented as already being `InsertNode`, no new code) — awaiting approval before code starts
- feat: tagy-core M7 — `Move` (`MoveDirection::Up`/`Down`), the first reordering Intent: swaps a target Node with its nearest sibling in that direction that is not hidden whitespace (W7), same parent only; `edit.rs`'s structural-replace gains `move_shape`, carrying both swapped endpoints' ids onto their new position and every skipped Node's id onto its own unmoved position; new **Move** glossary entry; close O12
- docs: open O12 in BACKLOG, draft the tagy-core M7 plan (`Move` up/down Intent, a new `move_shape` splice extension; same-parent swap only, cross-parent move deferred) — awaiting approval before code starts
- feat: tagy-core M6 — `Remark` (turns a target Node, or a run of adjacent siblings, into one Comment holding their own source text — the first multi-target Intent, `Vec<NodeId>`, refused unless every id exists, shares one parent, and the indices form a contiguous, gap-free, repeat-free run) and `Unremark` (parses a Comment's body back into Node(s) in its place); unlike `Wrap`/`Unwrap`, neither direction carries an id, matching their own fresh-id rule; found while scoping the plan and fixed first: `unwrap_shape`'s (M5) single-Node-group branch now falls back to the default path instead of a hard `Err` on a content mismatch, mirroring `wrap_shape`'s existing guard; close O11
- docs: open O11 in BACKLOG, draft the tagy-core M6 plan (Remark/Unremark Intents, a small `unwrap_shape` fix found while scoping it) — awaiting approval before code starts

### 2026-12-07
- feat: tagy-core M5 — `Wrap` (puts a new Element around a target Node) and `Unwrap` (removes an Element, keeping its children in place), both single-target; `edit.rs`'s structural-replace gains `wrap_shape`/`unwrap_shape`, carrying ids through the shape change, with `unwrap_shape` also tolerating a hoisted child merging with the Element's own former neighbor into one Text Node (a lossless reparse consequence, found during implementation and extended with owner approval); close O10
- docs: open O10 in BACKLOG, draft the tagy-core M5 plan (Wrap/Unwrap Intents, a `splice` extension that carries a Node's id through a shape change inside the touched range) — awaiting approval before code starts
- feat: tagy-core M4 — `InsertNode` (before/after/inside, from typed markup text) and `DeleteNode` (Node-only), the first Intents that change Node count; `edit.rs` gains a structural-replace mechanism (`apply_structural`/`locate`/`structural_replace`/`splice`) that carries every untouched Node's id across the edit and assigns fresh ids to new ones, via a new `Node.span`/`Session.next_id`; also tolerates a delete merging two adjacent whitespace Text Nodes into one, a lossless reparse consequence rather than a Refusal; close O9
- docs: open O9 in BACKLOG, draft the tagy-core M4 plan (InsertNode/DeleteNode Intents, the structural-replace mechanism for Node-count-changing edits) — awaiting approval before code starts
- feat: tagy-core M3 — `EditComment` (Comment text, refusing `--`), `EditDeclaration` (Declaration body only, delimiters kept intact by construction), `RenameAttribute` (Attribute rename, refusing a name collision); all three content-only, reusing M2's Edit pipeline unchanged; close O8
- docs: open O8 in BACKLOG, draft the tagy-core M3 plan (EditComment/EditDeclaration/RenameAttribute, completing the content-only editing surface) — awaiting approval before code starts
- feat: tagy-core M2 — the Edit pipeline (`edit.rs`: whole-document reparse + shape check, `Refusal`), plus `EditText`, `RenameTag`, `SetAttribute`/`RemoveAttribute` Intents, each content-only, never changing Node count/order; `dispatch` returns `Result<(), Refusal>`; `serialize()` returns the live text; close O7
- docs: open O7 in BACKLOG, draft the tagy-core M2 plan (Edit pipeline, EditText/RenameTag/SetAttribute/RemoveAttribute Intents) — awaiting approval before code starts
- feat: tagy-core M1 — workspace scaffold, strict-mode XML parser ported from the O4 spike onto `rowan`, Document tree projection with Node identity (W8), View rows with the default collapse rule (W5/W9), the Session seam (Load/Snapshot/Serialize) with two read-only Intents (select, toggle collapse); close O6, promote W11 to ADR 0001 + `docs/reference/ARCHITECTURE.md`
- docs: open O6 in BACKLOG, draft the tagy-core M1 plan (workspace scaffold, Document tree, read-only Session) — awaiting approval before code starts; mark O4 spike Landed in docs/plan/README.md
- docs: close O5 in BACKLOG — Raw pane, Move/copy/paste, Declaration and Trailing comment in the Detail panel, large-file warning
- docs: O5 component sketches — Detail panel Attribute table/Text panel, Wrap/Remark/Insert affordances

### 2026-11-30
- docs: O5 component sketches — View row node kinds, search/filter bar, Repair proposal screen
- docs: decide O5 shell layout (Problems list as a bottom drawer), design/ TSX+Tailwind mock-ups added
- docs: close O4 in BACKLOG, revise O1 and O3 specs with the spike's findings (xsd-schema chosen, dtd2xsd proven, one known not-wf gap tracked as W23)
- feat: O4 spike step 8, hand-written DTD-to-XSD translator proven on the full XHTML 1.0 Strict and DocBook 4.5 DTDs
- feat: O4 spike step 7, xsd-schema vs xmlschema harnesses on a multi-file XSD fixture; picked xsd-schema
- feat: O4 spike step 6, native and web (Node proxy) load timings for four 10 MB generated fixtures
- feat: O4 spike step 5, partial reparse edit pipeline, measured against a generated 10 MB XML fixture
- feat: O4 spike step 4, Markdown profile over pulldown-cmark offsets, measured against CommonMark spec examples
- feat: O4 spike step 3, HTML profile over html5gum tokens, measured against html5lib-tests tree-construction
- feat: O4 spike step 2, strict/lenient XML parser measured against W3C XML Conformance Test Suite
- feat: scaffold the O4 spike workspace and fetch its corpora (step 1)
- docs: draft the O4 spike plan
- docs: include the internal DTD subset in O3 Validate
- docs: align the O1 spec with O2 and O3 (Load inputs, Snapshot contents, stale notes)
- docs: approve the O3 spec
- docs: confirm O3 spec gap-fills (relative base, root placement, no partial Validate)
- docs: draft the O3 Validate spec
- docs: Lint skips duplicate IDs when Validate ran (revises O2); precise skip to W22
- docs: merge O3 fetch rules into one generic resource request
- docs: validate DTDs by translating them to XSD; spike in O4
- docs: drop the indentation and Trailing whitespace Lint rules (revises O2)
- docs: one deferred whole-document scheduler for Lint and Validate (revises O2)
- docs: fold the XSD crate spike into O4
- docs: O3 edge cases: refetch on location change, no tree no Validate, placement, broken schema
- docs: O3 schema-guided editing to Watching W21
- docs: O3 whole-document Validate deferred 300 ms; incremental to Watching W20
- docs: O3 schema fetch handshake, multi-round includes, failures as warnings
- docs: O3 schema source is the document's declared location; catalog to Watching W19
- docs: approve the O2 spec
- docs: O2 deprecated-tag list follows WHATWG; Further Notes closed
- docs: O2 tag-case rule confirmed as HTML only
- docs: O2 indentation rule measures the file's dominant unit
- docs: O2 Format keeps Trailing blank lines
- docs: O2 spec sets three shared severity levels
- docs: resequence open work: O2 Further Notes, then O3, O4, O5
- docs: O2 spec draft (Format and Lint); glossary adds Problem, Problems list, Lint fix
- docs: memo records the O2 boundary between Format and Lint fixes
- docs: memo records the three O2 Lint one-click fixes
- docs: O2 first-wave Lint rule set fixed; rule configuration watched as W18
- docs: memo records the O2 Format untouched list (whitespace-significant content)
- docs: O2 Format styles are fixed per Dialect plus `.editorconfig`; config file and style detection watched as W17
- docs: memo records the O2 Lint split into node-local and document-wide rules
- docs: record the O2 seam with O1 and open O5 (UI layout and sketches, before O3)
- docs: approve the O1 spec; O1 moves to Done
- docs: memo records that Repair stays in the O1 first wave, closing the simplification review
- docs: O1 drops the "Blank after" count and the Detail panel show-whitespace toggle
- docs: O1 Raw pane is always editable; Raw view and Raw write merge into one state driven by unapplied changes
- docs: O1 spec unifies leading comments, Trailing comment, and Trailing blank lines into the Extent rule
- docs: O1 first-wave Dialect detection uses the file extension only
- docs: O1 first wave drops the Declaration, Value type, and Dialect extension points, keeping only the fields
- docs: O1 insert becomes typed markup (prefilled per-format template) through the paste path
- docs: O1 parser plan uses one hand-written parser with XML and HTML profiles; html5gum becomes the fallback
- docs: O1 spec adds the Edit pipeline (text replacement, partial reparse, compare with the expected tree) as the one path for applying and refusing edits
- docs: O1 spec — Trailing whitespace and Trailing blank lines rules (W16); O2 notes Format/Lint handling
- docs: O1 spec — tentative parser plan; BACKLOG O4 parser spike
- docs: O1 spec — performance targets, windowed Snapshot, large-file warning; O2/O3 note live-check speed; W15
- docs: memo — W14 details (undo scope, move indentation, paste parsing, search defaults) confirmed
- docs: O1 spec — undo/redo, move, copy and paste, search and filter in the first wave (W14)
- docs: O1 spec — Raw pane with two-way mapping, Breadcrumb, and Repair for files that do not parse (W13)
- docs: O1 spec — trailing blanks open item narrowed to line-end whitespace
- docs: O1 spec — leading and trailing comments move with their node; trailing blanks added as an open item
- docs: O1 spec — whitespace-only CDATA is always shown (W7 exception)
- docs: O1 spec — an edit putting `]]>` inside CDATA is refused
- docs: Leaf node variants (Text/CDATA, Comment with Remark, Declaration with language extension point) and Value types as an optional layer; O1 spec revised

### 2026-11-27
- docs: draft O1 spec — document tree and editing session; glossary Session, Intent, Snapshot, View row, Detail panel
- docs: Lint and Validate results display and live timing decided; O2 discussion closed
- docs: architecture follows confy — pure-Rust core shared by TUI, web and Tauri app (W11)
- docs: Validate scope — DTD self-implemented, XSD via pure-Rust crate after wasm spike; no libxml2, no RELAX NG
- docs: Lint first-wave checks decided; new O3 Validate (XML only); libxml2 cross-platform findings in memo
- docs: O2 scope, indent source, Format rules decided; Markdown front matter as one raw element (W10 for key-value editing)
- docs: memo records order — discuss O2 first, then two specs (O1, O2)
- docs: memo overview lists W7–W9 under decided; W5 toggle state is session-only (W8)
- docs: decide whitespace text nodes, node identity, row layout (W7–W9); plan Format and Lint (O2)
- docs: memo overview of decisions so far; backlog W7–W9 parking-lot items
- docs: decide automatic Wrap tag rule (format/dialect default, editable; none in Markdown)
- docs: decide Wrap timing (manual and automatic)
- docs: decide two-node model (Element, Text node) and Wrap/Unwrap; wrap timing still open
- docs: record provisional mixed-content display rule (auto default, manual toggle remembered)
- docs: record dialect scope (SVG and XML dialects with XML, extensible dialect layer, detection order), package formats, templates out of scope
- docs: initialize repo-docs skeleton (dev profile), glossary, backlog, MIT license
