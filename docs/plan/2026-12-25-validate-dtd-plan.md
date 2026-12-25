# tagy-core M32: Validate against a DTD

Status: Done; approved by the owner 2026-12-25, with the recommended answer to each question

**Goal:** tagy checks an XML document against the DTD that it names or contains, and lists what does not fit (BACKLOG O62).

**Source of truth:** the [Validate spec](../spec/2026-11-30-validate.md), all stories except the parts for XSD (2, and
9 to 12 for XSD) and, when question 3 is answered as recommended, for downloads (3 and 8).

**Not in this plan:** XSD (question 1). HTML and Markdown. Checking only what changed (W20). Choosing a DTD by hand.

## What was measured

Measured 2026-12-25, before this plan.

**Which files name a schema.** Of 789 XML files on the owner's computer, those of test collections left out:

| Names | Files |
|---|---|
| Apple's DTD for `.plist` | 165 |
| W3C's DTD for SVG 1.1 | 8 |
| an XSD | 2, copies of one file |
| a DTD inside the file, or beside it | 0 |

**The engine of the spec**, `xsd-schema`, now 0.4.1, on 10 MB:

| | Native | wasm, median | wasm, worst |
|---|---|---|---|
| XSD, no mistakes | 37 ms | 66 ms | 94 ms |
| Apple's DTD as an XSD, no mistakes | 62 ms | 98 ms | 99 ms |
| the same, 80,000 mistakes | 77 ms | 120 ms | 123 ms |

As wasm it is 3.6 MB (1.1 MB compressed). The whole core of the web page is now 0.55 MB (0.19 MB compressed).

**A DTD turned into an XSD, as the spec says, is wrong for XHTML and SVG.** A DTD knows no namespaces, but an XSD does.
A correct XHTML file with its usual `xmlns` was refused at its first **Element**: "Element 'html' is not declared". In
the trial of the spec the examples had no `xmlns`, so this was only noted there. `xlink:href` in SVG gets lost too.

**A browser may not download** Apple's or the SVG DTD: these servers do not allow it for other pages. W3C's XHTML DTD
and Maven's XSD may be. The page also forbids itself every other address, and a browser never gives a page the file
beside the opened one.

## Questions for the owner

| # | Question | Recommended |
|---|---|---|
| 1 | DTD and XSD together, or DTD first? | **DTD first**, XSD as its own item after it. 173 of the 175 files name a DTD. XSD needs the large engine, and a second thread on the web page to stay fast |
| 2 | How is a DTD checked? The spec says: turned into an XSD, no own checker. | **An own checker in the core**, against the spec. It compares names as written, as a DTD does, so XHTML and SVG are right. It needs no package. It is more code of our own, with the W3C test files to check it |
| 3 | Where does a DTD come from? The spec says: fetched when a file is opened, also from the network. | **Without the network for now.** Apple's and the SVG 1.1 DTD are built in, found by their address, and work offline and on the web page. The terminal also reads a DTD on the computer. Any other address gives one warning that it is not loaded. So opening a file never tells a server about it. The other way needs a network package in the terminal, a looser rule on the web page, and still fails there for Apple and SVG |

With other answers the plan changes and comes back to the owner.

## Behavior

1. **When.** Together with **Lint**, 300 ms after the last action and after a file is opened. Nothing is changed, and
   saving does not ask.
2. **Which DTD.** The one that the DOCTYPE names, with the one inside the file; the inner one wins. Without a DOCTYPE
   nothing is checked. When no **Element** is declared at all, as when the DOCTYPE has only entities, nothing is checked
   either: else every **Element** would be a mistake.
3. **What is found**, each an error (✖) at its **Node**:
   - an **Element** or **Attribute** that is not declared, or not allowed there; `xmlns` and `xmlns:…` are always allowed
   - a required child that is missing (at its parent), or a required **Attribute**
   - text where only **Elements** may be, or anything in an **Element** that must be empty
   - the wrong root **Element**
   - an **Attribute** with a value that is not in its list, not the fixed one, or not a name where one is needed
   - an ID that is there twice, and a reference to an ID that is not there
4. **Not checked:** the children of an **Element** that has an entity of the file's own in it, as tagy does not put
   its content in; and whether a notation or an unparsed entity is declared.
5. **One mistake, one Problem.** After a child that does not fit, the rest of that parent's children are not reported.
6. **Duplicate ID** is found by **Validate** when it ran, else by **Lint**, never by both.
7. **No DTD.** When it cannot be read or understood, one warning (▲) at the root **Element** says which and why. Nothing
   is checked then but **Lint**.
8. **Each DTD is read once** while the file is open, and again only when the DOCTYPE names another.
9. **The list** has the **Problems** of both in the order of the document. The number shows the sign of the most severe.

A DTD can ask for other files, also in a harmful way. So the core has a limit for the size after all entities are put in, and
for the number of files.

## Tasks

Each ends with its tests, documents and one commit.

- [x] **1. Reading a DTD.** Entities, conditional sections, the inner and the outer part, the **Resource requests**
      in the **Snapshot** and the **Intent** that answers them. Verify: Apple's, SVG 1.1 and XHTML 1.0 Strict are read
      whole; a file asked for once; a missing, a broken and a harmful one.
- [x] **2. The check.** Behavior 2 to 7 and 9. Verify: a test for each kind of mistake and its **Node**; the W3C test
      collection: its valid files have no **Problem**, its invalid ones have, and every exception is named here; the 173
      files of the owner are looked at for false alarms; 10 MB measured, also as wasm.
- [x] **3. The terminal.** The ✖ in the tree, the number and the list; DTDs on the computer. Both languages. Verify:
      tests, and by hand in `tmux`.
- [x] **4. Design.** Errors beside warnings on page `13`. Verify: screenshots. **The owner approves before task 5.**
- [x] **5. The web page.** Verify: tests in both browsers, also without a network.
- [x] **6. Finish.** 10 MB in both browsers; what changed against the spec noted in the documents; XSD as a new item in the
      BACKLOG with the times above; close O62; push, and check the public page.

## Done so far

**Task 1, 2026-12-25.** The built-in SVG 1.1 DTD declares the same as the modules at W3C, and `plist.dtd` the same as
Apple's: compared **Element** by **Element**. XHTML 1.0 Strict is read whole. Of the W3C test files every DTD of a valid
document is read; three of invalid ones are not, as an entity there ends in the middle of a declaration or a group.

**Task 2, 2026-12-25.** Of the W3C files the 384 valid ones have no **Problem**. Of the 125 invalid ones 72 have; each of the
other 53 was looked at, and `NOT_FOUND` in `tests/validate.rs` lists them by why: the mistake is in the DTD and the
document fits; `standalone="yes"` is not true; a notation or an unparsed entity is not declared; no **Element** is
declared. Of the owner's 173 files 167 have no **Problem**, and what is found in the other six, SVG files, is right:
**Attributes** and **Elements** that the DTD of SVG 1.1 does not have. A check of 10 MB, median, wasm in V8:

| | |
|---|---|
| `.plist`, no mistakes | 20 ms |
| `.plist`, 119,048 mistakes | 24 ms |
| SVG, no mistakes | 36 ms |
| SVG, 126,583 mistakes | 42 ms |
| SVG, an ID in every **Element** | 49 ms |

**Task 3, 2026-12-25.** By hand in `tmux`: an XHTML file with W3C's DTD and its three entity files beside it, the same
with the address of W3C, and a `.plist` file, in both languages. What is wrong comes first in a message and the path last, as
the list cuts what is too long.

**Task 4, 2026-12-25.** Drawn on page `13`, in two new sections. One question came up: the messages
are longer than those of **Lint**, and a phone cuts them. A: they stay cut. B, recommended: the bottom row has the
message of the chosen entry whole when the list cuts it. The owner approved, with B.

**Task 5, 2026-12-25.** In Chrome and Firefox: an error and its color, a DTD beside the file, the cut message at 360 px,
and the DTD of SVG 1.1 without a network.

**Task 6, 2026-12-25.** The documents are done, and XSD is O70. 10 MB, from the key `p` right after an edit to the drawn list,
so with the check in it, median:

| | Chrome | Firefox |
|---|---|---|
| no DTD, before this plan | 50-53 ms | 55 ms |
| no DTD | 53 ms | 56-58 ms |
| `.plist` | 38-39 ms | 46-50 ms |
| SVG, an ID in every third **Element** | 52-53 ms | 64-66 ms |

Above 50 ms. The owner decided, 2026-12-25: first O71, which makes it faster, then the push. After O71:
19-20 ms without a DTD, 15-17 ms for `.plist`, and 30-33 ms for SVG, in both.

## Risks

- **Speed.** **Lint** alone takes 11 to 48 ms as wasm on 10 MB. With **Validate** the check can pass 50 ms; how much is not
  known before task 2. When it does, the owner decides with the number.
- **More to see.** All 165 `.plist` files are now checked. Task 2 looks at what that finds before anything is shown.
- **An own checker can be wrong** where the engine would not be. The W3C test files are the guard.
