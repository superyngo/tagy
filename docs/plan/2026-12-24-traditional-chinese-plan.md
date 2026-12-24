# tagy in Traditional Chinese

Status: Approved 2026-12-24, with the recommended answer to all three questions

**Goal:** `tagy-tui` and the web page work completely in Traditional Chinese or English, including the
reasons the core gives for a **Refusal** and the errors of a broken file (BACKLOG O39). The desktop app
(O32) gets it with the web page.

**Terminology:** no new entry. The glossary stays English; the Chinese words are in "Words" below and
move to `docs/reference/` with task 2.

**Not in this plan:** Simplified Chinese or other languages, Chinese documentation, translating the
document itself.

## What there is now

| Where | Texts | Found by |
|---|---|---|
| `tagy-core`, refusals | English strings made where the edit is refused, some with a name in them | `session.rs`, `edit.rs` |
| `tagy-core`, errors of a file | English strings made by the parser | `syntax/xml.rs` |
| `tagy-tui` | English strings throughout the drawing code, and some notices | `ui.rs`, `app.rs`, `field.rs`, `file.rs`, `main.rs` |
| `web/` | all in one file | `strings.ts` |

A host gets only a finished English sentence from the core (`Refusal.message`, `TextError.message`), so
it cannot translate it without comparing sentences.

## Design

1. **The core gives a reason, not a sentence.** `Refusal` and `TextError` hold a `Reason`: an enum with
   one variant for each reason and the names it mentions. `Reason::text(language)` gives the sentence.
   The English sentences stay exactly as they are.
2. **Both languages stand side by side in a `match`.** A missing translation does not compile. In
   `web/`, the Chinese table has the type of the English one, with the same effect.
   `rust-crossplatform-app` advises JSON catalogs in the core that fall back to English. Not followed:
   that needs a JSON parser in the core and lets a missing text pass unseen.
3. **The core never looks up the language**; it is always passed in. `tagy-ffi` keeps the chosen one and
   sends finished sentences, so the page's types do not change.
4. **Reasons only a programming error can cause** ("RenameTag targets an Element") stay English, in one
   variant. No key or click leads to them.
5. **Key names, `CDATA`, markup, file names and messages of the system** stay as they are.

## Which language

| Host | First that applies |
|---|---|
| `tagy-tui` | `--lang en` or `--lang zh-TW`; then `LC_ALL`, `LC_MESSAGES`, `LANG`; then English |
| Web page | what was chosen on the page, remembered on this device; then the browser's language; then English |

- Any Chinese (`zh…`) gives Traditional Chinese, as there is no Simplified.
- The page has the choice in the **Keys** window (`?`), so the header stays as approved. Changing it
  redraws the page at once and keeps the file, the changes and any text being typed.
- `tagy --help` stays English: half of it comes from the `clap` library.

## Words

| English | Chinese | English | Chinese |
|---|---|---|---|
| Node | 節點 | Document tree | 文件樹 |
| Element | 元素 | Detail panel | 詳細資料 |
| root Element | 根元素 | Raw pane | 原始文字 |
| Attribute | 屬性 | Breadcrumb | 路徑 |
| tag | 標籤 | search, match | 搜尋、符合項目 |
| text | 文字 | Filter | 篩選 |
| comment | 註解 | proposed changes | 建議的修改 |
| declaration | 宣告 | accept, decline | 接受、拒絕 |
| Wrap in a tag | 包進標籤 | apply, drop | 套用、捨棄 |
| Unwrap | 拆掉外層標籤 | not well-formed | 語法有誤 |
| turn into a comment | 轉成註解 | unsaved | 尚未存檔 |
| turn back from a comment | 從註解還原 | undo, redo | 復原、重做 |

Sentences are short and say what to do, as in English: "write & as &amp;" is "& 要寫成 &amp;";
"nothing to undo" is "沒有可以復原的動作".

## Tasks

Each ends with its checks, changelog, docs and one commit.

- [x] **1. Core.** `Reason` and both languages. → verify: every present test of an English message passes
      with its sentence unchanged; a new test makes each reason a user can cause and checks that its
      Chinese has the same names in it; the wasm target builds.
      Built 2026-12-24. The words of the table are now in `reason.rs`; the table moves to
      `docs/reference/` with task 2, where the first labels need it.
- [ ] **2. Terminal.** `--lang`, the environment, all texts of `tagy-tui` in one new file. → verify:
      the present tests run in fixed English whatever the computer's language; screens in Chinese at 80 and at 40
      columns, with nothing cut in the middle of a character; the built `tagy` opened, edited, refused,
      repaired and saved in Chinese.
- [ ] **3. Web.** Design page for the choice first, **reviewed by the owner before the code**. Then
      `tagy-ffi`, the Chinese table and the choice. → verify: tests in Chrome and Firefox in both languages;
      changing the language while typing loses nothing; screenshots of each window at full and narrow width.
- [ ] **4. Finish.** Owner reads the Chinese in both programs; corrections; `README.md`,
      `ARCHITECTURE.md`; close O39.

## Risks

- **Chinese letters are two columns wide.** The terminal's key line has to drop hints sooner. It already
  measures width, not letters; task 2 checks which hints are left at 80 columns.
- **Many small changes in the core.** The unchanged English sentences and their tests guard them.

## Questions for the owner

1. **Are the words right?** Any in the table can be changed now at no cost. **Recommended: as listed.**
2. **Follow the computer's language by itself?** **Recommended: yes**, with the choice above to change it.
   The other answer is to start in English until Chinese is chosen.
3. **Where to choose on the web page?** **Recommended: in the Keys window**, as it is chosen once at
   most. The other answer is a button in the header: easier to find, but the header is tight when narrow.
