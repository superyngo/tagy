# tagy-core M29: complete the XML editing

Status: Done 2026-12-24; approved that day, with the recommended answer to all three questions

**Goal:** close the gaps between XML editing in tagy and its spec (BACKLOG O44 and O65): cut and paste, several
**Nodes** at once, tidy lines after each edit, and other XML files such as SVG.

**Source of truth:** stories 5, 34-40, 42, 47, 54-56 and 68 in the
[document-tree spec](../spec/2026-11-27-document-tree.md), with its sections "Comments and Remark", "Move, copy, and
paste", "Wrap and Unwrap" and "Whitespace".

**Not in this plan:** **Format** (O60), which re-indents on command; drag and drop; several **Nodes** that are not
side by side; the internal clean-up of `Move` (O50).

## What happens today

Tried on 2026-12-24 with the built core, except where a symbol is named.

| Action | Today |
|---|---|
| Cut | No key and no menu item in either host. `Session::cut` takes the comments out of the file but does not return them (`session.rs` `cut`) |
| Paste a **Node** of several lines at another depth | Only its first line gets the new indentation |
| Insert inside `<a/>` | Refused |
| Unwrap | Leaves a line of only spaces where each tag was, and the children stay too deep |
| Wrap an **Element** on its own lines | `<n><w>` and `</w></n>` on one line; one **Node** at a time |
| Add an **Attribute** to a text | Not offered: the text must be wrapped first (`app.rs` `on_detail_key`) |
| Move into another parent | `MoveTo` joins lines and leaves one of spaces, but no host has a way to do it |
| Open `a.svg` | Refused by the core, so in both hosts (`session.rs` `Session::load`) |
| Spaces with a line break inside `xml:space="preserve"` | No row |

## Keys

| Key | Does | On the web page also |
|---|---|---|
| `X` | cuts the selected **Nodes** | menu item; `Cmd+X`, `Ctrl+X` |
| `Shift+↑`, `Shift+↓` | selects one more **Node** beside, or one less | `Shift` + click |
| `a` in the **Detail panel** of a text | asks for a tag, wraps the text, then asks for the **Attribute** | same |

confy cuts with `x`, but in tagy `x` shows the text. `c`, `X`, `d`, `t` and `r` act on all selected **Nodes**.

## Behavior

1. **Cut takes what it returns.** The text holds the **Node**, its leading comments and its **Trailing comment**.
   Copy stays the **Node** alone, as the spec says.
2. **Lines inside follow.** Inserted or pasted markup that gets a line of its own is shifted as a whole to its new
   depth. Blank lines stay empty. Lines inside **CDATA** and `xml:space="preserve"` stay as they are. The spec asks
   this for a move only; cut and paste is how a **Node** moves to another parent, so it must look the same.
3. **`<a/>` opens by itself.** Inserting inside makes it `<a>` and `</a>`. Its **Attributes** and ID stay.
4. **Unwrap leaves no trace.** The lines of the two tags go away and the children move out one level. An empty
   **Element** goes with its line.
5. **Wrap.** Text, and anything inside a line, is wrapped in place as today. **Elements** on lines of their own get
   the new tags on lines of their own, one level further out.
6. **Several Nodes** are always side by side in one parent, with what is between them. `Shift+↓` at the last one does
   nothing. Any other move ends it. `K` and `J` with several selected are refused with a reason.
7. **`xml:space="preserve"`** counts for everything inside, until an inner `xml:space="default"`. All spaces there
   have a row, and an edit there adds, shifts and removes no spaces of its own.
8. **File names.** `.xml .svg .xhtml .xsd .xsl .xslt .wsdl .rss .atom .plist .xaml .mml .gpx .kml`, in upper or lower
   case. All are plain XML; none gets features of its own. The installed app offers itself for the same ones.
9. **Undo** takes each of these back in one step. An **Attribute** on a text takes two: the tag, then the
   **Attribute**.

## Tasks

Each ends with its tests, documents and one commit.

- [x] **1. Other XML files.** The list in the core and on the web page (file window, installed app), the messages in
      both languages. Verify: a test opens each ending in the core; one test keeps both lists the same; an `.svg`
      opens in both hosts.
- [x] **2. Tidy lines.** Rules 2 to 5 for one **Node**. Verify: each row of the first table as a test, also with CRLF,
      tabs, a file on one line, and text around it; the random edit sequences pass; undo gives the same bytes and IDs.
- [x] **3. `xml:space="preserve"`.** Rule 7. Verify: tests for rows, for the inner `default`, for adding and removing
      the **Attribute**, and for each edit inside.
      *Done; not public before task 4: many SVG files have the **Attribute** on their root, and the
      new rows look empty. With 10 MB, setting it on the root during a search takes 52 ms; everything else
      is under 50 ms.*
- [x] **4. Design.** Several selected rows, Cut in the menu, and the row of a text of only spaces, on the design pages. Verify: screenshots.
      **The owner approves before any web code of tasks 5 and 6.**
      *Page `10`, approved 2026-12-24. Rows of only spaces show signs (`↵`, `→`, `·`), in both hosts.*
- [x] **5. Cut.** Rule 1, `X`, the menu item, the system's keys. Verify: cut and paste to another parent keeps the
      comments and looks hand-written, in both hosts and both browsers.
- [x] **6. Several Nodes.** The selection in the **Session** and the **Snapshot**; copy, cut, delete, wrap and
      **Remark** for it; the keys and the mouse. Verify: tests for each action, with the **Filter** on, with hidden
      **Comments**, and undo; by hand in `tmux`.
- [x] **7. An Attribute on a text.** Both hosts. Verify: a test in each.
- [x] **8. Finish.** All actions under 50 ms with 10 MB, or the owner decides with the measured time; `README.md`,
      `ARCHITECTURE.md`, `ui-guide.md`, the glossary, the lists of keys; close O44 and O65; push, and check the public
      page.
      *With 10 MB the new actions take 40 ms or less, but for two cases. Undo of a cut, a **Wrap** and its undo take 0.3 to 0.4 s
      when they are for every **Node** of the file (100,000 **Nodes** and more), as all of it is parsed again.
      Setting `xml:space` on the root during a search takes 52 ms. Accepted by the owner.*

Tasks 1 and 2 change no screen, so they can go public before the design is approved.

## Risks

- Tasks 2 and 3 touch the code that keeps the IDs of **Nodes**, where the hard errors were until now (O49). The
  random edit sequences get the new rules before the code changes.
- Some terminals keep `Shift+↑` for themselves. The key list then names a key that does nothing there; checked in
  `tmux`, and by the owner in his own terminal.
- Selecting 100,000 **Nodes** side by side must stay fast: the **Snapshot** gives the range of rows, not each ID.

## Questions

1. **Cut with `X`?** Recommended: yes. The other way is `x` as in confy, and a new key for the text.
2. **Wrap with lines of its own (rule 5)?** Recommended: yes. Otherwise one **Element** is wrapped as today, and
   several look untidy.
3. **Move into another parent: with cut and paste only, for now?** Recommended: yes. `MoveTo` then gets its own
   BACKLOG row, to be repaired together with drag and drop, as nobody can reach it today. A **Node** gets a new ID
   when pasted; that shows only in that it is open or closed as at first.
