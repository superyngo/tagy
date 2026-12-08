# tagy-core M6: Remark and Unremark Intents (XML)

Status: Draft

**Goal:** add `Remark` (turns a target Node, or a run of adjacent sibling Nodes, into one Comment
holding their own source text) and `Unremark` (the inverse: parses a target Comment's text back
into Node(s) in its place) — the next Intent pair in the **Node**-count-changing family M4/M5
started, reusing the same structural-replace mechanism with no new `edit.rs` shape function, plus
one small fix to an existing one (Task 1) found while scoping this plan. Unlike M4/M5, `Remark`
ships its full multi-target scope now rather than single-target first (owner decision, see "Open
questions").

**Source of truth:** `docs/spec/2026-11-27-document-tree.md` (O1, approved), §Comments and Remark
user stories (25-27), §Node identity ("**Remark** gives the new **Comment** a new ID; un-**Remark**
gives the restored **Nodes** new IDs" — unlike **Wrap**/**Unwrap**, neither direction carries an
id across the edit). Follows on from `docs/plan/2026-12-07-tagy-core-m5-plan.md` (M5, done) — read
it first; this plan only lists what changes.

**Terminology:** follows `docs/reference/glossary.md` — **Remark** (one entry covers both
directions, same as **Wrap**/**Unwrap** share one entry each), **Comment**, **Node**, **Intent**,
**Edit pipeline**. No new glossary entry needed; the Intent names `Remark`/`Unremark` split one
glossary term into two Intents, the same way `Wrap`/`Unwrap` already do.

## Found while scoping this plan: a latent `unwrap_shape` gap

M5's `unwrap_shape` (§Edit pipeline, `edit.rs`) only checks that `old_range` is one **Element**
and that `new`'s replacement lines up with its children's count *after merging* — it never checks
that the replacement is actually that Element's children moved, only that the *count* matches.
Where a single child (after any boundary merges) doesn't actually match content-wise, it calls
`carry_ids`, which returns `Err` on a mismatch; `unwrap_shape` propagates that `Err` instead of
falling back to `splice`'s normal path (`wrap_shape` already guards this correctly with
`let Ok(...) = carry_ids(...) else { return Ok(None) }` — only `unwrap_shape`'s single-Node-group
branch is missing the same guard).

This was harmless through M5 — nothing yet produced a same-count, content-mismatched replacement
for a one-child Element — but a single-target `Remark` does, on exactly the common shape of an
Element with one child (e.g. `<title>Report</title>`): replacing it with one Comment is the same
shape `unwrap_shape` already pattern-matches on count alone, so it would wrongly try `carry_ids`
between the old child and the new Comment, hit the content mismatch, and refuse the `Remark` with
a confusing `Err` instead of falling through to the correct (fresh-id) default path. A multi-target
`Remark` (`old_range.len() > 1`) never reaches this at all — `wrap_unwrap_boundary` only tries
`wrap_shape`/`unwrap_shape` when `old_range.len() == 1` — but the single-Node case (the common one)
still needs Task 1 fixed first.

## Not in M6

Left to later plans, each a BACKLOG row of its own once this one is done:

- Upfront validation of the Comment body (`--`, a trailing `-`, or HTML's nested-comment rule) —
  the reparse's own XML comment grammar check refuses a bad `Remark` generically, the same
  convention M5's `Wrap` used for tag names (confirmed, see "Open questions").
- Move, copy/cut/paste, search/filter, **Extent**-aware delete, undo/redo — unchanged deferrals
  from the M5 plan's "Not in M5".

## File structure

```
crates/tagy-core/src/
  edit.rs       `unwrap_shape`'s single-Node-group branch gains the same "fall back to Ok(None)
                on a carry_ids mismatch" guard `wrap_shape` already has — no new shape function;
                `Remark`/`Unremark` fall through to `splice`'s existing default path (fresh ids
                for everything in the touched range), matching §Node identity's "Remark gives
                the new Comment a new ID; un-Remark gives the restored Nodes new IDs".
  session.rs    Intent gains Remark(Vec<NodeId>), Unremark(NodeId); dispatch arms; `remark`/
                `unremark` methods.
                `remark` locates every target, confirms they share one parent and that their
                indices (sorted) form one contiguous run with no gaps or repeats — otherwise
                refused as "not adjacent siblings" — then replaces the whole span from the first
                target's start to the last target's end with `<!--` + that slice's own source
                text + `-->`, through `apply_structural` with `old_range` covering all of them.
                `unremark` is unchanged in shape from the original single-target plan: replaces
                one Comment's span with its own body text and lets `apply_structural` reparse
                whatever that parses into.
crates/tagy-core/tests/
  intents.rs    Remark/Unremark success and refusal tests: a single target (Leaf and
                one-child-Element, the latter exercising Task 1's fix), a run of adjacent
                siblings, and the "not adjacent siblings" (different parents, or a gap) refusal;
                plus a "the new Comment/restored Node(s) got a never-seen-before id, and every
                untouched Node kept its own" check.
```

## Task 1: fix `unwrap_shape`'s single-group content-mismatch case

**Files:** `crates/tagy-core/src/edit.rs`

- [ ] Change the single-Node-group branch's `carry_ids(single, n)?` to return `Ok(None)` (not
      propagate `Err`) when `carry_ids` fails, mirroring `wrap_shape`'s existing
      `let Ok(...) = carry_ids(...) else { return Ok(None) }` guard.
- [ ] Add a unit- or `tests/intents.rs`-level regression case: an Element with exactly one child
      and no boundary-merge neighbors, replaced by something that is not that child (what a
      single-target `Remark` produces) — falls through to the default path instead of a spurious
      `Refusal`.

**Acceptance:** every M4/M5 test still passes unchanged (the fix only changes behavior on an input
that previously hit the `Err` branch, which nothing currently exercises).

## Task 2: `Remark` Intent (single target or a run of adjacent siblings)

**Files:** `crates/tagy-core/src/session.rs`

- [ ] `Intent::Remark(Vec<NodeId>)`: one or more target ids. Refused when the list is empty, any
      id does not exist, the ids do not all share one parent, or their indices in that parent's
      children (sorted) are not one contiguous run with no gaps or repeats (covers duplicates:
      a repeat shrinks the unique count below the list length, which the same single check
      catches) — message "targets are not adjacent siblings" either way, no need to distinguish
      the two causes.
- [ ] On success: replaces the span from the first (lowest-index) target's own span start to the
      last (highest-index) target's own span end with `<!--` + that slice's original source text
      + `-->`. Runs through `apply_structural`, `old_range` the full index span covering every
      target (`min_index..max_index + 1`).
- [ ] Refused when the range sits at the top level *and* includes the document's only root
      Element (the same blanket check `DeleteNode`/`Unwrap` already apply, generalized to "any of
      the targets", pre-checked on the existing tree, no parse needed to know it). No other
      upfront content validation (see "Open questions") — an invalid result (`--` in the source
      text, or remarking a Comment that's part of the run, which embeds a literal `<!--` inside
      the new Comment's body) is caught by the reparse and refused generically.

**Acceptance:** Session-level tests —
- Single target: a Leaf and an Element with exactly one child (exercising Task 1), each remarked
  into a Comment; `serialize()` gained exactly `<!--`/`-->` around the target's original text, the
  new Comment got an id never seen before, every other Node kept its id.
- Adjacent siblings: two or three consecutive children of the same Element remarked together into
  one Comment spanning all of them (including whatever sits between them in the source); same
  id-stability checks.
- Refusals: nonexistent id anywhere in the list, ids from different parents, ids that skip a
  sibling in between, and remarking the document's only root Element — each leaves `serialize()`
  unchanged.

## Task 3: `Unremark` Intent

**Files:** `crates/tagy-core/src/session.rs`

- [ ] `Intent::Unremark(NodeId)`: replaces the target Comment's whole span with its own body text
      (sliced from the Comment's content span), unchanged — the same "splice existing text back
      in and reparse" trick `Unwrap` uses, needing no new fragment-parsing-in-isolation step.
      Runs through `apply_structural`: the target's own index is replaced by however many Nodes
      the body parses into (zero for an empty comment, one or more otherwise — this is also how a
      multi-sibling `Remark` undoes: one `Unremark` call restores every Node it held).
- [ ] Refused when the target does not exist or is not a Comment (a parallel to `Unwrap`'s "not an
      Element" refusal). No upfront root-Element-count check at the top level, unlike `Remark`:
      knowing whether the restored content leaves the document with exactly one root Element
      needs parsing the body anyway, which the reparse already does — relying on its generic
      refusal is both correct and simpler (confirmed, see "Open questions").

**Acceptance:** a Session-level test unremarks a Comment holding a single Element's source text,
and another unremarking a Comment created from a multi-sibling `Remark` (restoring every original
Node, each with a fresh id, in order); confirms `serialize()` lost exactly the `<!--`/`-->` and
every other Node kept its id; unremarking a nonexistent id, a non-Comment target, or a top-level
Comment whose body does not parse into exactly one root Element is refused with `serialize()`
unchanged.

## Task 4: tests

**Files:** `crates/tagy-core/tests/intents.rs`

- [ ] Collect Tasks 2-3's acceptance tests into the existing file, same shape as M2-M5's.
- [ ] Task 1's regression case (Element-with-one-child Remark) lives here too, alongside the
      ordinary success/refusal pairs — no separate test file or shared helper, matching M5's
      "inline `row_id`/`all_ids` checks" style.

**Acceptance:** `cargo test -p tagy-core` green; `cargo check -p tagy-core --target
wasm32-unknown-unknown` and `tests/no_fs_gate.rs` still pass unchanged.

## Task 5: docs

**Files:** `CHANGELOG.md`, `docs/plan/BACKLOG.md` (open and close this plan's row),
`docs/reference/ARCHITECTURE.md`, `docs/plan/README.md`

- [ ] `docs/reference/ARCHITECTURE.md`: add the two new Intents, and `unwrap_shape`'s fix, to the
      current-state module description.
- [ ] Close this plan's BACKLOG row; move this plan from "In progress" to "Landed" in
      `docs/plan/README.md`.
- [ ] CHANGELOG entry.

**Acceptance:** same doc-closing mechanics as M1-M5's closing tasks.

## Build-order rationale

Task 1 fixes the one latent gap `Remark` would otherwise hit, before either Intent depends on the
path it's fixing — found by reading `edit.rs` while scoping this plan, not during implementation,
so it goes first rather than becoming a mid-implementation surprise like M5's boundary-merge
finding. Tasks 2-3 add one Intent at a time, each independently testable. Task 4-5 are the same
gate-and-paperwork shape as M1-M5's closing tasks.

## Open questions for the owner

Resolved in the owner's first review of this plan (recorded here, not re-asked):

- `Remark`'s scope is single target *or* a run of adjacent siblings, shipped together now (not
  split single-target-first like M4/M5) — confirmed.
- `Intent::Remark(Vec<NodeId>)`, validated for one shared parent and a contiguous, gap-free,
  repeat-free index run — confirmed over the alternative (`Remark(NodeId, NodeId)` first/last
  pair).
- `Unremark`'s signature is unaffected by `Remark` going multi-target (it already returns however
  many Nodes the body parses into) — confirmed.
- The top-level "only root Element" guard generalizes to "any of the targets" for `Remark`, and
  stays absent (deferred to the reparse) for `Unremark` — confirmed.
- `Remark` gets no upfront body validation (`--`, a trailing `-`, remarking a Comment that's part
  of the run); an invalid result is only caught by the reparse and refused generically, the same
  convention M5 used for `Wrap`'s tag name — confirmed.
- Task 1's fix belongs in this plan, not a separate BACKLOG row, since nothing shipped today is
  actually broken by it (M5 has no Intent that triggers the gap) — confirmed.

Still open:

- None — ready to implement unless this revision surfaces a new concern.
