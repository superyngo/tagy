# tagy-core M4: InsertNode and DeleteNode Intents (XML)

Status: Done

**Goal:** add the first two **Intents** that change **Node** count — `InsertNode` (before, after,
or inside a target **Node**, from user-typed markup text) and `DeleteNode` (removes exactly the
target **Node**, not yet its full **Extent**) — closing the "insert/delete Node" item M2 and M3
both deferred as "the biggest item deferred" (§Edit pipeline's "expected tree" comparison and
new-ID assignment for added/removed **Nodes**). Everything else that can also change **Node**
count or order (**Wrap**/**Unwrap**, **Remark**/un-**Remark**, move, copy/cut/paste,
search/filter) stays deferred; this plan builds the one shared mechanism they will all reuse, the
same way M2's `edit.rs` let M3 add three more Intents with no new mechanism.

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Edit pipeline, §The
Session seam, §Node identity (W8), §Move, copy, and paste ("Insert is paste of typed text"),
§Testing Decisions. Follows on from `docs/plan/2026-12-07-tagy-core-m3-plan.md` (M3, done) — read
it first; this plan only lists what changes.

**Terminology:** follows `docs/reference/glossary.md` — **Node**, **Leaf node**, **Element**,
**Intent**, **Edit pipeline**, **Session**, **Extent**. No new term: "insert"/"delete Node" are
plain English over existing vocabulary, same as M2's `RenameTag`/`SetAttribute`.

## Not in M4

Left to later plans, each a BACKLOG row of its own once this one is done:

- **Extent**-aware delete: `DeleteNode` removes exactly the target **Node**'s own span, nothing
  around it. The spec ties **Extent** (leading comments, **Trailing comment**, **Trailing blank
  lines**) to delete, move, *and* cut together ("delete, move, and cut act on its Extent") — one
  shared mechanism, not worth three-quarters building now for delete alone. `DeleteNode` gains
  **Extent** once move/cut land and need it too.
- **Wrap**/**Unwrap**, **Remark**/un-**Remark**, move, copy/cut/paste, search/filter. Each of
  these can also change **Node** count or order; this plan's structural-replace mechanism (Task
  2) is built so they can reuse it unchanged, the same reason M3 reused M2's `edit.rs` — but
  wiring any of them up is still its own plan.
- Undo/redo. Same reasoning M2/M3 gave: clearer once there is more than one kind of
  Node-count-changing **Intent** to pressure-test ID preservation against.
- `InsertNode`'s "inside" position always appends as the last child; no indentation or whitespace
  handling (the spec's "an inserted Node takes the indentation of its preceding sibling" is
  Format-adjacent (O2) and deferred with it, same as M1-M3's "whitespace is never rewritten"
  convention).
- Inserting plain text immediately next to an existing **Text node** where the two would merge
  into one bigger **Text node** on reparse (XML has no seam between adjacent character data) is
  refused as a shape mismatch, not silently merged — see "Open questions".
- A "parse a fragment in isolation, in a given parent's context" step. `InsertNode`'s text is
  spliced straight into the whole document and reparsed in place (same whole-document reparse
  convention M2/M3 use) — it works because the fragment is always inserted where it will actually
  live. **Paste**/un-**Remark** need to parse text that is not yet anywhere in the document, which
  is new work for whenever they land.
- `DeclarationKind` split, a dedicated PI-target span, **Front matter**, HTML and Markdown
  parsers, **Repair**, **Raw pane**, **Detail panel**, **Breadcrumb**, **Problems** (O2),
  **Resource requests** (O3), a `serde`/wasm wire contract for `Intent`, the spec's partial
  reparse — all unchanged deferrals, same as M1-M3.

## File structure

```
crates/tagy-core/src/
  tree/
    node.rs       + Node gets a whole-span field `span: Range<usize>`: every byte the Node
                    owns, delimiters included (an Element's open tag through its close tag; a
                    Comment's `<!--`/`-->`; a Declaration's `<?`/`?>` or `<!DOCTYPE`/`>`; a
                    CDATA Text node's `<![CDATA[`/`]]>` shell; a plain Text node's own content).
                    Needed to insert immediately before/after a target Node and to delete one
                    outright. Distinct from each Leaf's existing content-only `span` — InsertNode
                    and DeleteNode never touch that one.
    project.rs    capture the new span from `node.text_range()` (or the token's own range for
                  a plain Text node) while walking; no change to any span M1-M3 already capture.
                  `project()` also returns the next never-yet-used id alongside the Nodes, so
                  Session can seed its own counter without a second tree walk.
  edit.rs         + a structural-replace mechanism (Task 2): given the Session's current Nodes,
                  the id of the parent whose children list changed, the old child-index range
                  the edit replaced, and the freshly reparsed Nodes, confirms everything outside
                  that one parent's touched range still matches by content (the same check
                  `assert_same_shape_except` already does) and returns the final Node list with
                  ids carried over for every untouched Node and freshly allocated ids (from the
                  Session's counter) for every newly created one. Mismatches (wrong shape outside
                  the touched range, or the touched range itself parsing into something other
                  than the expected run of new/removed siblings) are a Refusal, same as every
                  other Edit pipeline check.
  session.rs      Session gets `next_id: u32` (seeded at `load` from `project()`'s next id);
                  Intent gains InsertNode(NodeId, InsertPosition, String),
                  DeleteNode(NodeId); new public InsertPosition enum: Before, After, Inside.
  lib.rs          re-export InsertPosition alongside the existing public types
crates/tagy-core/tests/
  intents.rs      insert/delete success and refusal tests, plus an "ids of every untouched Node
                  survived the edit" check per success case — new, M2/M3 never needed it since
                  nothing before this plan changed Node count.
```

## Task 1: Node whole-span field

**Files:** `crates/tagy-core/src/tree/{node.rs,project.rs}`

- [x] Add `span: Range<usize>` to `Node` (on the outer struct, not `NodeKind` — every variant
      needs one, so it does not belong duplicated per kind).
- [x] `project` captures it from the `rowan` node's/token's own range while walking; no change to
      any span M1-M3's tests already pin.
- [x] `project()` returns `(Vec<Node>, u32)` — the Nodes plus the next never-yet-used id — so
      `Session::load` can seed its own counter (Task 3) without walking the tree again.

**Acceptance:** every M1-M3 test still passes unchanged (additive field, and the `project()`
signature change is mechanical — every caller already has the whole result in hand). A new unit
test confirms slicing the source text at a Node's `span` returns exactly that Node's own
serialized form, including a Comment's `<!--`/`-->`, a Declaration's delimiters, and a CDATA Text
node's `<![CDATA[`/`]]>` shell.

## Task 2: the structural-replace mechanism (`edit.rs`)

**Files:** `crates/tagy-core/src/edit.rs`

- [x] A function that, given the old Nodes, the id of the parent whose children list changed
      (`None` for the top-level list), the half-open index range of that parent's *old* children
      the edit replaced, the freshly reparsed Nodes, and a mutable `next_id` counter:
      1. Locates the same parent in the freshly reparsed Nodes (its ancestors, found by
         old-index path since nothing above the touched parent changed shape) and confirms every
         sibling list above and beside that path still matches by content, exactly as
         `assert_same_shape_except` does today.
      2. Within the parent's children, confirms the prefix before the old range and the suffix
         after it still match the new tree's children by content, and carries over their old ids.
      3. Whatever the new tree has in place of the old range (zero new Nodes for a delete, one or
         more for an insert) gets freshly allocated ids, recursively, for every Node in those new
         subtrees — never reusing an id, in or out of session.
      4. A new range of the wrong shape (e.g. the parser merged text across the edit point —
         see "Open questions") is a `Refusal`, same as a parse failure. One such shape is allowed
         rather than refused: a delete whose two immediate neighbors are both plain Text Nodes
         merges them into one on reparse (removing whatever separated two text runs joins them, a
         lossless consequence of the deletion) — found during implementation, extended with owner
         approval (option 2 of three offered) rather than refusing it or pulling Extent in early.
- [x] `InsertNode`/`DeleteNode` (Tasks 3-4) build their replacement text and call this plus
      `edit::apply`'s existing splice-and-reparse step; neither duplicates the comparison.

**Acceptance:** no Intent shape of its own to test in isolation (§Testing Decisions: "a good test
drives the Session only") — covered entirely by Tasks 3-4's Session-level tests, same as M2's
Task 2.

## Task 3: `InsertNode` Intent

**Files:** `crates/tagy-core/src/session.rs`, `crates/tagy-core/src/lib.rs`

- [x] `pub enum InsertPosition { Before, After, Inside }`.
- [x] `Intent::InsertNode(NodeId, InsertPosition, String)`: splices the given text at a byte
      offset derived from the target's new whole-span field — `Before`/`After` the target's own
      span (any **Node** kind); `Inside` right before the target's close tag, appended as the
      last child (target must be an **Element** — refused otherwise, since only an Element has
      children). Runs through Task 2's mechanism: the target's parent's children range at the
      insertion point is replaced by whatever the spliced text parses into.
- [x] Refused when the target **Node** does not exist, `Inside` targets a non-Element or a
      self-closing one (no close tag to insert before), or the result does not reparse into a
      clean insert at that one point (including the adjacent-Text-node-merge case — see "Open
      questions").

**Acceptance:** a Session-level test inserts a new sibling Element before/after/inside a target
and confirms `serialize()` gained exactly the new text at the right point, every pre-existing
Node's id unchanged, and the new Node(s) got ids never seen before; inserting unparseable text,
or `Inside` a non-Element, is refused with `serialize()` unchanged.

## Task 4: `DeleteNode` Intent

**Files:** `crates/tagy-core/src/session.rs`

- [x] `Intent::DeleteNode(NodeId)`: removes exactly the target's whole span (no **Extent** — see
      "Not in M4"). Runs through Task 2's mechanism: the target's parent's children range at the
      target's index shrinks by one.
- [x] Refused when the target does not exist, or is a document's sole remaining root Element (an
      XML document must keep exactly one — see "Open questions").

**Acceptance:** a Session-level test deletes a Node and confirms `serialize()` lost exactly its
span and nothing else, every remaining Node's id unchanged; deleting a nonexistent id, or the only
root Element, is refused with `serialize()` unchanged.

## Task 5: tests

**Files:** `crates/tagy-core/tests/intents.rs`

- [x] Collect Tasks 3-4's acceptance tests into the existing file, same shape as M2/M3's.
- [x] A shared "every untouched Node kept its id" helper, alongside the existing "changed only
      the targeted span" one — the new check M2/M3 never needed.

**Acceptance:** `cargo test -p tagy-core` green; `cargo check -p tagy-core --target
wasm32-unknown-unknown` and `tests/no_fs_gate.rs` still pass unchanged.

## Task 6: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md` (O9 → Done), `docs/reference/ARCHITECTURE.md`,
`docs/plan/README.md`

- [x] `docs/reference/ARCHITECTURE.md`: add the whole-span field, the structural-replace
      mechanism, and the two new Intents to the current-state module description.
- [x] Close O9 in BACKLOG; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [x] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1-M3's closing tasks.

## Build-order rationale

Task 1 adds the one span every later task needs. Task 2 builds the shared mechanism once,
de-risking it before either Intent depends on it — the same order M2 used for spans then
splice-reparse-verify. Tasks 3-4 add one Intent at a time, each independently testable against
Task 2. Tasks 5-6 are the same gate-and-paperwork shape as M1-M3's closing tasks.

## Open questions for the owner

- Confirm the M4 cut above — `InsertNode` and `DeleteNode`, both Node-only (no **Extent**, no
  indentation) — is the right third slice, versus a smaller one (`InsertNode` alone, leaving
  delete for its own plan) or pulling **Extent** in now so delete matches the spec in full.
- `InsertNode`'s "inside" position always appends as the last child (no "first child" or "at
  index N" option in the first wave) — OK, or should the first wave support inserting at an
  arbitrary child index?
- Inserting text that merges with an adjacent **Text node** on reparse (no XML seam between two
  runs of character data) is refused outright rather than attempting anything smarter. OK to ship
  this limitation, or should **Text node** targets be refused specially up front with a clearer
  reason than a generic shape-mismatch message?
- `DeleteNode` refuses deleting a document's only root Element (an XML document needs exactly
  one). Confirm this is the right refusal rather than, say, silently allowing an empty document
  (which `Session::load` could never have produced in the first place, since the parser requires
  a root Element).
- The structural-replace mechanism (Task 2) walks the touched parent's ancestors by old-index
  path rather than comparing ids, since the freshly reparsed tree's ids are not yet meaningful.
  This mirrors how M1-M3 already compare Nodes positionally under the hood; flagging it in case a
  different approach (e.g. giving `project()` a way to carry forward known ids directly) is
  preferred before this becomes the pattern every later structural Intent copies.
