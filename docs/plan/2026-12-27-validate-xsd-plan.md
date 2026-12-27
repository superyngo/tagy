# tagy-core M37: Validate against an XSD

Status: Put off by the owner, 2026-12-27 (question 1, choice A). Nothing is built. Questions 2 and 3 are still open

**Goal:** in the terminal, tagy checks an XML document against the XSD files on the computer that it names, and lists
what does not fit (BACKLOG O70).

**Source of truth:** the [Validate spec](../spec/2026-11-30-validate.md), with the changes that the owner made for DTDs
([M32 plan](2026-12-25-validate-dtd-plan.md)): nothing is loaded from the network.

**Not in this plan:** the web page (question 2). Downloads (question 1). XSD 1.1. Checking only what changed (W20).
Choosing an XSD by hand. Namespaces that stand for an XSD (W19).

## What was found

Measured 2026-12-27 on the owner's computer, before this plan. The trial code is not kept.

**The owner's files gain nothing from this plan as it is.** Two files name an XSD, copies of one. They name
`http://www.isotc211.org/2005/gmd/metadataEntity.xsd`, an address in the network. tagy would say that it is not loaded,
and check nothing. The same holds for most `sitemap.xml` and `pom.xml` files, which name an address too.

**The engine: `xsd-schema` 0.4.1 stays the best one.** By its own count it passes 99.96% of the W3C tests for XSD 1.0, in
a build with its part for XSD 1.1.

| Package | Why, or why not |
|---|---|
| `xsd-schema` 0.4.1 | Takes one **Element** after the other from tagy's own tree, so each mistake is at its **Node** |
| `fastxml` 0.13.0 | Parses the text again, 4 to 34 times slower, and gives a line and a path, not a **Node** |
| `uppsala` 0.12.4 | Reads the files itself, which the core must not do; gives only a line |
| `xmlschema` 0.0.22 | By its own count 96.1% of the W3C tests |

**Times** on 10 MB, median ms, fed from a tree that is already there:

| Document | Native | wasm |
|---|---|---|
| long texts, no mistakes | 24 | 45 |
| many short **Elements**, no mistakes | 65 | 112 |
| the same, 95,344 mistakes | 104 | 151 |

BACKLOG O70 says that a second thread is needed for this. It is not: the check can stop between two **Elements**. Cut
into parts of 8 ms, no part took longer than 8.3 ms.

**Size.** The engine makes a program about 3.2 MB larger; `tagy` is now 3.8 MB. As wasm it is 3.5 MB, 1.1 MB compressed;
all of tagy's wasm is now 1.6 MB.

**Real XSDs.** Those for sitemaps, Maven, Excel, PowerPoint, Word and medical documents (CDA) load, with up to 14 files
each. Most are ready in at most 18 ms. Word's takes 420 ms, once when a file is opened. COLLADA's needs W3C's
`xml.xsd`, which the package contains, but the core has to hand it over.

**The mistakes found** are those of `xmllint`, in a small file with one mistake of each kind. But the engine reports one
wrong child more than once: 11 entries where `xmllint` has 7.

## Questions for the owner

| # | Question | Choices | Recommended |
|---|---|---|---|
| 1 | Build it now? | **A** Put it off, with this plan kept. **B** Build it for XSDs on the computer. **C** B, and a key that downloads the XSD when the owner asks for it; needs a network package and its own part of this plan | **A**, unless the owner has, or expects, XML files with their XSD beside them; then **B** |
| 2 | The web page? | **A** Only say that it cannot read the XSD, as for a DTD. **B** Take an XSD that is dropped on the page; 1.1 MB more to download, and its own design | **A**. A page never gets the file beside the opened one, so the engine would have nothing to read |
| 3 | A document with a DTD and an XSD? | **A** The XSD alone is used. **B** Both | **A**. One mistake is then one **Problem** |

The rest of this plan is for 1B, 2A and 3A.

## Behavior

1. **When.** With **Lint**, as for a DTD: 300 ms after the last action, and after a file is opened.
2. **Which XSD.** All that `xsi:schemaLocation` and `xsi:noNamespaceSchemaLocation` of the root **Element** name, and
   what these include or import. The prefix may be another than `xsi`; its namespace counts. The same attributes further
   inside are not looked at.
3. **Where from.** A path, beside the document or beside the XSD that names it. W3C's XSDs for `xml:` and `xlink:` are
   built in. Any other address is not loaded.
4. **One file missing or wrong:** one warning (▲) at the root **Element** says which and why, and nothing is checked but
   **Lint**. This is the rule of the spec; so an XSD that imports an address is not used either.
5. **What is found** is an error (✖) at its **Node**: a missing child at its parent, a wrong **Attribute** at its
   **Element**.
6. **One mistake, one Problem.** After a child that does not fit, the rest of that parent's children are not reported.
7. **Entities of the file's own** are not put in. An **Element** with one in its text or **Attributes** is not reported
   for its content or that value.
8. **Duplicate ID** is found by **Validate** when it ran, else by **Lint**, never by both.
9. **The messages** are in both languages. tagy has its own words for the common ones: not declared, not allowed here,
   something missing, a required or unknown **Attribute**, a value that does not fit its type, text where none may be, a
   key that is there twice or missing. For any other it says that the XSD does not allow this, with the engine's English
   words after it.
10. **A key during the check** stops it. The key is handled at once, and the check starts again 300 ms after the last one.

## How it is built

| File | Change |
|---|---|
| `crates/tagy-core/Cargo.toml` | `xsd-schema` behind a feature `xsd`, off by default |
| `crates/tagy-tui/Cargo.toml` | turns `xsd` on. `tagy-ffi` does not, so the web page does not grow |
| `crates/tagy-core/src/xsd.rs`, new | the names in the root **Element**; loading over **Resource requests**; the walk over the tree; from the engine's codes to `Reason` |
| `crates/tagy-core/src/dtd/mod.rs` | `Place` and `Files` move to a file that both use |
| `crates/tagy-core/src/session.rs` | `Session::check_while(go_on)`: as `Intent::Lint`, but asks `go_on` every few hundred **Nodes** and gives up on a no; the check then stays due |
| `crates/tagy-core/src/reason.rs` | the messages. "DTD" in those about files becomes "DTD" or "XSD" |
| `crates/tagy-tui/src/{main,app}.rs` | calls it, with a look for a key as `go_on` |

No new part of the **Snapshot** or of `types.ts`. The marks, the number and the list are those of M31 and M32, so no
design page is needed.

## Tasks

Each ends with its tests, documents and one commit.

- [ ] **1. Loading.** Behavior 2 to 4. Verify: tests with files of several rounds, each asked for once; a missing file, a
      broken one, an address, `xml:` built in, a circle of includes; without the feature the warning for the web page.
      The real XSDs above load.
- [ ] **2. The check.** Behavior 5 to 9. Verify: a test for each kind of mistake and its **Node**; for a set of valid
      and invalid files, the same **Elements** are wrong as by `xmllint`, and every exception is named here; 10 MB
      measured.
- [ ] **3. The terminal.** Behavior 1 and 10. Verify: tests, and by hand in `tmux`, in both languages: a file with its
      XSD beside it, a mistake put right, a key during a check of 10 MB.
- [ ] **4. Finish.** Verify: the web page's wasm has not grown by more than the messages, and its tests pass in both
      browsers; `ARCHITECTURE.md`, `development.md`, `glossary.md`, `README.md`; close O70.

## Risks

- **A key that waits for the check.** `p`, and going to the next **Problem**, check first when a check is due, and that
  one cannot stop. On 10 MB of short **Elements** it takes 65 to 104 ms, above the goal of 50 ms. Task 2 tries to make it faster;
  if it stays above, the owner decides with the number.
- **Word's XSD** blocks for about 0.4 s, once for each opened file, and no key stops that. No other one came near it.
- **A large package from one author**, about 35 packages with what it needs. If it is given up, the feature can be
  turned off without touching the rest.
- **Patterns.** Without its part for XSD 1.1 the engine accepts some wrong patterns in an XSD. Correct ones are read right.
