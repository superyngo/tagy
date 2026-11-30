# 2026-11-27 起始發想

## 目前總覽（截至 2026-11-27）

下方各節是當天的思考過程，依時間順序保留；過程中寫的「尚未決定」「傾向」已被後面的定案取代，以本節為準。正式紀錄：詞彙見 `../reference/glossary.md`，決定與待辦見 `../plan/BACKLOG.md`（W1–W12、O1–O3）。

### 已定案

- **定位**：confy 的姊妹作，樹狀瀏覽＋無損編輯；節點是 tag + attributes，不是 key-value。
- **格式範圍**：先做 XML（含 SVG 等方言）與 HTML；Markdown 收進同一棵樹。之後：OOXML → EPUB、ODF（zip 包 XML，共用打包層）。不做：HTML 模板（Vue、Svelte、JSX、BBCode）。
- **不做格式轉換**：只做統一編輯（共用樹解析、操作邏輯、介面）；任何樹都可輸出為標準 XML（HTML → XHTML）。
- **Markdown 命名**：沿用 CommonMark XML（`cmark -t xml`）。
- **方言**：共用 XML 解析器；方言功能是可擴充的一層（例如 SVG 預覽）。偵測順序：副檔名 → 根元素 → namespace。
- **節點模型**（2026-11-30 修訂）：只有 element 能有子節點；其餘都是葉節點，分四種變體——文字（CDATA 是帶旗標的文字；編輯內容含 `]]>` 時拒絕並說明原因）、註解、宣告。葉節點沒有 tag、沒有 attributes、沒有子節點。
  - `<b class="x">世界</b>` 是 `<b>` 包著一個文字節點。
  - `<span>外圍<b>世界</b>天地</span>` 是 span 底下三個並排子節點（混合內容）。
- **包裹（wrap）／拆包（unwrap）**：文字要有 tag 或 attributes，唯一方式是包裹。
  - 觸發：手動指令，或自動（對文字節點做只有 element 能做的事，例如加 attribute）。
  - 自動包裹的 tag：格式或方言給預設值，使用者可改。HTML 預設 `<span>`；通用 XML 留空由使用者填，方言可提供預設；Markdown 不允許自動包裹。
- **Markdown metadata（front matter）**（2026-11-30 修訂）：`---` YAML 或 `+++` TOML 整塊當成一個宣告節點（種類 `front_matter`，內文語言 `yaml`／`toml`），原文保存；存檔原樣寫回，格式化與 lint 不碰。之後：選取時在詳細面板用 confy 的鍵值編輯器開啟（W10）。
- **架構**：比照 confy，TUI → web → app（桌面／行動）通吃。`tagy-core`（純 Rust：解析、樹模型、無損編輯、格式化、lint、Validate、所有編輯狀態；不做檔案 I/O、無 C 依賴，必須能編成 `wasm32-unknown-unknown`）、`tagy-tui`（ratatui，原生呼叫 core）、`tagy-ffi`（wasm-bindgen 包裝）、`web/`（TypeScript UI）、`tagy-tauri`（包住 web UI 的 Tauri 外殼，只補原生檔案 I/O；編輯在 webview 內的 wasm core 進行）（W11）。
- **註解**：照原文位置成為兄弟節點之一（父節點由語法決定，不必猜層級）；淡色顯示，可一鍵全部顯示／隱藏；可編輯、插入、刪除。歸屬比照 confy：緊貼在上方、無空行的是前置註解，刪除節點時一起刪；同一行在後的是 Trailing comment，不成為列，顯示在詳細面板。Remark 切換：註解掉時遇到 `--` 或巢狀註解就拒絕；取消註解要在父節點語境下解析通過才換回，否則拒絕並說明原因（W6）。
- **宣告節點**：XML 宣告、PI（任何位置）、doctype（XML 含內部 DTD、HTML）、front matter；候選：Markdown 連結參考定義。帶種類與內文語言；第一版只以原文編輯，格式化與 lint 不碰。預留擴充點：依內文語言掛上對應的編輯器與格式化（例如 front matter 用 confy 鍵值編輯器）（W10）。
- **文字編輯與導覽（W13）**：第一版就做，比照 confy——Raw pane（樹、Raw view 唯讀、Raw write 可編輯，Apply／Cancel）可與樹隨時切換；雙向對應（選節點 → 選取原文，移動游標 → 選到所在節點）；breadcrumb（根到選取節點的路徑，點段落選祖先，Raw pane 中也即時更新）。
- **無法解析的檔案（W13）**：只有 XML 系會發生。先寬鬆修補（Repair），列出錯誤（行、欄、原因）與修改差異讓使用者確認；接受則載入、標為未儲存；不接受則以 Raw write 開啟原文、標出錯誤，Apply 解析成功才有樹。Raw write 的 Apply 解析失敗也走同一流程。
- **編輯輔助（W14）**：第一版就做——復原／重做（每個改動文件的操作，含 Apply 與接受 Repair；復原時連 ID、選取、收合一起回來）、搬移（同層上下移與跨層；前置註解與 Trailing comment 跟著走；縮排配合新的兄弟節點）、複製／剪下／貼上（以原文文字進出剪貼簿；貼上時在目標位置當片段解析，失敗就拒絕）、搜尋與篩選（tag、attributes、葉節點文字；篩選保留祖先）。
- **大檔案效能**：目標以 10 MB XML 為基準——開檔原生 1 秒、網頁 3 秒內，單次編輯後畫面更新 50 毫秒內（起點，benchmark 後調整，進 CI）；Snapshot 只帶 host 要求的可見範圍列與總列數；復原記錄只存每步變動；大檔案的即時 Lint／Validate 留給 O2、O3；超過 50 MB 先警告再開；串流或部分載入不進第一版（W15）。
- **行尾空白與節點後空行（W16）**：行尾空白（Trailing whitespace）原樣保留，只有編輯該段或 Format 才會改；Raw pane 與詳細面板可開「顯示空白」（`·`、`→`，只是畫面）；tagy 插入、搬移、貼上不產生行尾空白。節點後的連續空行（Trailing blank lines）比照 confy 歸屬於該節點：刪除、搬移、剪下一起帶走，複製與 Remark 不包含；Markdown 保證區塊間至少一行空行；詳細面板顯示唯讀「Blank after」。Format 刪行尾空白（Markdown 硬換行、`<pre>`、`xml:space="preserve"`、CDATA、註解、宣告除外），Lint 回報但無一鍵修正；空行數是否統一由 O2 決定。
- **型別**：模型一律存原字串（無損）；型別是可選的資訊層，來自 schema（XSD／DTD）或方言，用於詳細面板的型別化輸入與 Validate 提示，只提示不擋。第一版不做，只預留擴充點（W12）。
- **空白文字節點（W7）**：保留在模型中，存檔原樣寫回（無損）。樹上只隱藏含換行的空白（縮排）；同一行的空格（如 `<b>甲</b> <i>乙</i>`）是內容，照常顯示。`<pre>`、`xml:space="preserve"` 內一律顯示。新節點的縮排參考兄弟節點。
- **格式化、lint、Validate**：格式化只由使用者下指令執行（整份或子樹）；lint 與 Validate 只指出問題、不改檔，於開檔、載入 schema、每次編輯提交後即時執行，編輯期間暫停；只提示、不擋編輯與存檔。細節見下方 O2、O3 兩節。
- **節點識別（W8）**：解析時給每個節點內部 ID，同一次編輯期間不變。跨工作階段不保存收合狀態，重開回到自動預設。
- **列的顯示（W9）**：tag 與 attributes 同一列顯示，過長截斷；選取後在詳細面板以鍵值表編輯 attributes（借用 confy）。
- **編輯管線**（2026-11-30）：原文是唯一的文件狀態，樹由它解析而來。每個改動文件的操作都走同一條路：換算成原文替換＋預期的樹（ID 已配好）→ 只重新解析包住改動的最小 element（不行就整份）→ 與預期比對，一致才採用，否則拒絕。所有拒絕規則都是這一個檢查；Raw 套用與 Repair 沒有預期的樹，沿用「原文未變的節點保留 ID」；復原存被替換的原文與 ID。借鏡 confy 的 block edit 設計。效能由 O4 spike 驗證。

### 暫定（需實際操作後調整）

- **混合內容的顯示**：預設自動判斷（子節點有文字就收合成一行，全是 element 就展開）；使用者可手動切換，狀態只記到本次編輯結束（W8）。收合與展開只是畫面，不改模型。

- **解析器（待 spike 驗證，O4）**：沿用 confy 的 `rowan` 當共同無損語法樹，節點樹是它的檢視。XML 與 HTML 共用一個自寫 lexer／parser，分兩種設定：XML（嚴格＋寬鬆，寬鬆用於 Repair）與 HTML（大小寫不分、void 元素、script／style、可省略結尾、無引號屬性）；HTML 設定過不了測試集才改用 `html5gum` 切 token、自己建樹（`html5ever` 不給位置且會搬節點），與瀏覽器樹不同處由 Lint 回報；Markdown 用 `pulldown-cmark` 的 offset iterator 轉成 CommonMark XML 名稱。

### 待處理

- 寫三份 spec：O1 節點模型等（2026-11-30 已核准：`../spec/2026-11-27-document-tree.md`）；O2 格式化與 lint；O3 Validate。O2、O3 引用 O1。

---

## 思考過程

## 出發點

- 通用標註語言解析編輯器：XML / OOXML / HTML / XHTML / Markdown。
- 參考 `~/repos/wenv`、`~/repos/confy` 的樹狀解析與編輯。
- 與 JSON 等 key-value 結構不同：節點是 tag + attributes。

## 五種格式其實三類

- 嚴格樹：XML、XHTML。
- 寬鬆樹：HTML（HTML5 解析規則把任何輸入變成確定的樹）。
- 其他：OOXML 是 zip 裡多個 XML（像專案資料夾）；Markdown 沒有 tag，結構是隱式的。

## 範圍

- 先做 XML、HTML；Markdown 的隱式結構收斂進同一棵樹。
- OOXML 列為之後延伸。

## 轉換的討論

- Markdown ↔ HTML 自然（Markdown 是照 HTML 子集設計）。
- HTML → XML 一定可行（輸出 XHTML），代價是原始寫法被正規化。
- XML → HTML / Markdown：同詞彙換語法可行；自訂 tag 跨詞彙需要對照規則。
- 分界不是方向，而是「同詞彙換語法」vs「跨詞彙」。
- confy 的核心是無損往返；轉換本質有損，兩者是不同模式。

## 定案（2026-11-27，已確認）

- 不提供格式間轉換。
- 提供統一的編輯：共用樹解析、操作邏輯與介面。
- 任意樹都可輸出為標準 XML（HTML → XHTML）。
- Markdown 節點沿用 CommonMark XML 命名（`cmark -t xml`）。

## 尚未決定

- 混合內容（`<p>你好 <b>世界</b>！</p>`）在樹中如何呈現：每段文字展開成節點，還是收合成一行整段編輯？

## 追加定案（2026-11-27，已確認）

- SVG 及其他 XML 方言（RSS/Atom、MathML、XAML、plist、pom.xml、Android layout、GPX/KML、DocBook…）跟 XML 一起做，共用 XML 解析器。
- 針對方言提供彈性擴展（例如 SVG 預覽）。
- 方言偵測：副檔名優先，再看根元素和 namespace（例如 `.xml` 分不出 RSS 還是 Maven）。
- EPUB、ODF 列入 OOXML 後續規劃（同為 zip 包多個 XML）。
- HTML 模板（Vue、Svelte、JSX、BBCode）先不做。

## 混合內容的顯示（暫定，2026-11-27）

- 自動判斷與手動切換並用：預設自動（子節點有文字就收合，全是 element 就展開）。
- 使用者可手動切換並記住狀態。
- 保留調整空間，需實際上手操作後再定。

## 文字節點模型（定案，2026-11-27）

- 模型只有兩種節點：element 與文字節點（隱式，不能有 attribute、不能有子節點）。
- `<b class="x">世界</b>` 是 `<b>` 裡包著一個文字節點，不是第三種節點。
- 提升就是包裹（wrap）；反向為拆包（unwrap）。
- 包裹時機：手動 vs 由動作觸發，差別在是否必須先選好 tag；傾向手動，尚未定案。

## 包裹時機（定案，2026-11-27）

- 文字節點維持不能有子節點（`<span>外圍<b>世界</b>天地</span>` 是 span 底下三個並排子節點）。
- 包裹 = 手動觸發 + 自動觸發（對文字節點做只有 element 能做的事，例如加 attribute）。
- 自動包裹的 tag：格式或方言給預設值，使用者可改。
  - HTML 預設 `<span>`。
  - 通用 XML 留空讓使用者填；方言可提供預設值。
  - Markdown 不允許自動包裹（文字不能帶 attribute）。

## 空白、節點識別、列顯示（定案，2026-11-27）

- W7 原考慮存檔時統一重新縮排（C），但那是格式化而非 lint，且會吃掉 HTML 行內空白、讓別人檔案的 diff 變成整份；改採保留空白（A），格式化與 lint 另行規劃。
- 補充：只隱藏含換行的空白。
- W8、W9 採 A（見總覽）。

## 格式化與 lint（O2，討論完畢）

- 範圍：整份文件與選取的子樹都支援（子樹格式化可讓 diff 只限於正在改的部分）。（定案）
- 縮排來源：預設依序退回（從檔案推斷 → 使用者設定 → 格式預設）；另有全域設定可改為一律使用使用者設定。（定案）
- 格式化改動範圍（只改縮排，不改內容）：（定案）
  1. 子節點全是 element：每個一行並重排縮排。
  2. 混合內容：內部完全不動（HTML 多一個換行就多一個空格）。
  3. `<pre>`、`xml:space="preserve"`：內部不動。
  4. attributes 過長不換行（第一版不做）。
  5. Markdown 第一版不做格式化（縮排有語意）。
- lint 第一版檢查：（定案）
  1. 縮排不一致（tab／空格混用、偏離推斷單位）；混合內容、`<pre>`、`xml:space` 不查，與格式化一致。
  2. HTML 被解析器自動修補之處（未閉合、錯置的標籤），標出無法無損的地方。
  - 之後：重複 `id`、行尾空白等。schema 檢查屬 Validate，另案（使用者希望優先，討論中）。

## Validate（O3，討論完畢）

- Validate 為獨立功能：BACKLOG O3、P1、獨立一份 spec。lint 查寫法與風格，Validate 依 schema 查結構合法性；兩者結果顯示在同一處（O2 第 5 題一併決定）。（定案）
- libxml2 跨平台調查（2026-11-27）：
  - 桌面：Linux、macOS 直接可用；Windows 可行但需 MSVC 建置工具與手動設定（社群提供做法）。可靜態連結（`LIBXML2_STATIC`）。Rust 綁定 `libxml` crate 建置時需要 libclang（bindgen）。來源：https://github.com/KWARC/rust-libxml
  - WebAssembly：`libxml` crate 不支援 wasm32；libxml2 本身可用 Emscripten 編成 wasm，現成套件 `libxml2-wasm`（瀏覽器與 Node，支援 DTD／XSD／RELAX NG 驗證）。但要從 JS 端呼叫，網頁版與桌面版會是兩條程式路徑。來源：https://github.com/jameslan/libxml2-wasm
  - 功能風險：libxml2 NEWS 寫明 RELAX NG「狀態不佳、長期移除候選」；Schematron 2.15 起預設關閉、預計 2.16 移除；`libxml2-wasm` 已將 RELAX NG 標為 deprecated。專案由志工以盡力而為方式維護。來源：https://gitlab.gnome.org/GNOME/libxml2/-/raw/master/NEWS
  - 結論：DTD、XSD 穩；RELAX NG 有被移除的風險。
- 決定（使用者，2026-11-27）：需要網頁版；第一版只做 DTD 與 XSD，RELAX NG 拿掉。（定案）
- 純 Rust 替代方案調查（2026-11-27）：
  - `xsd-schema` 0.3.2：XSD 1.0 W3C 測試 99.96% 通過、1.1 為 99.7%；含少量 unsafe（附 Miri 驗證）；授權 Apache-2.0 OR MPL-2.0；README 未提 wasm，需實測。來源：https://github.com/semyonc/xsd-schema
  - `xmlschema` 0.0.14：W3C 已判定測試 96.1%；`forbid(unsafe_code)`、無 C，明確以支援 WebAssembly 為目標。來源：https://github.com/sebastienrousseau/xmlschema
  - 兩者都是 0.x，仍年輕。
  - 自行從頭實作 XSD：規格龐大（型別衍生、替換群組、identity constraint、約 45 種內建型別、自有 regex 方言、import／include），不划算。DTD 規模小，可自行實作。
- 決定（2026-11-27）：不用 libxml2。XSD 採純 Rust crate，先做 wasm 實驗比較 `xsd-schema` 與 `xmlschema` 再選；DTD 自行實作。（定案）
- 使用者補充：UI 打算用 Tauri 跨平台。
- 決定（2026-11-27）：架構比照 confy（見總覽「架構」）。純 Rust 驗證的另一理由：TUI 沒有 JS，`libxml2-wasm` 在 TUI 用不了。（定案）
- O2 第 5 題，結果呈現（lint 與 Validate 共用）：（定案）
  1. 樹上標記：有問題的列顯示嚴重度（顏色＋符號），問題在收合的子孫裡時，標記冒泡到祖先列。
  2. 問題清單：TUI 底部窗格、web／app 面板；點一筆跳到節點。
  3. 一鍵修正：只限 lint「縮排不一致」，做法是對該子樹執行格式化；Validate 不自動修正。
  4. 執行時機（比照 confy）：開檔、載入 schema、每次編輯提交後即時執行；編輯框開著時暫停，顯示上次提交的結果；只提示，不擋編輯與存檔（confy 的 Soft constraint）。大檔案效能（debounce、只查變動子樹）留到實作。

## 葉節點變體與型別（2026-11-30）

- 使用者提出：宣告型節點（front matter、PI、doctype 等）能否統一處理；CDATA 能否簡化為特殊顯示的文字節點；註解希望可顯示、可編輯、可切換（語法檢查通過）。
- 觀察：標記語言的註解在語法上一定位在某個 element 裡，父節點沒有歧義，不像 YAML、TOML 要靠縮排猜；真正的難題是搬移、刪除時的歸屬。
- 決定：只有 element 能有子節點，其餘為葉節點四種變體（文字、CDATA 旗標、註解、宣告）；front matter 從 element 改為宣告節點；宣告節點預留依語言的編輯與格式化擴充點。（定案，修訂 W6、W10）
- 使用者提問：是否完全沒考慮型別？回答：標記語言語法上全是字串，型別來自 schema、方言或宣告內文。決定：模型存字串，型別為可選資訊層，第一版不做，只預留擴充點。（定案，W12）

## O1 Further Notes 逐項（2026-11-30）

1. CDATA 內容出現 `]]>`：選項有自動拆段（存回後變兩列）、拒絕、改成一般文字並轉義（丟掉外殼）。決定：拒絕並說明原因，與「不合法的編輯一律拒絕」一致，保持無損與一段一列。（定案）
2. 只有空白的 CDATA：選項有套用 W7（含換行就隱藏）或一律顯示。決定：一律顯示——CDATA 是作者刻意寫的，不是排版縮排，隱藏會讓人看不到也無法選取、刪除。（定案，補進 W7）
3. 搬移時帶走前置註解：先前依 confy 已定「前置註解在搬移與刪除時都跟著節點」，只是搬移不在第一版。決定：規則直接寫進 spec（日後加入搬移時，前置註解與 Trailing comment 一起搬）；搬移本身是否進第一版留到第 5 項。（定案）
- 使用者另提：trailing blanks 怎麼處理？已記入 O1 spec Further Notes 與總覽待處理，之後逐項討論。
- 使用者補充：trailing blanks 指每行行尾的空白（換行前的空格、tab）。
4. 無法解析的檔案：選項有拒絕載入、以原文模式開啟、寬鬆修補後載入。使用者決定：寬鬆修補（C），但先提示錯誤並顯示修改之處讓使用者確認，不接受就回到原文模式（B）。另補充：文字編輯器第一版就要做，可與樹切換（比照 confy 的 Raw pane：Raw view／Raw write）。雙向對應也進第一版；之後再補充 breadcrumb 也做。（定案，W13）
- 使用者同意第 4 項的三處補充細節：Apply 後原文未變的節點盡量保留 ID；Raw write 有未 Apply 的修改時暫停游標對應；breadcrumb 對葉節點以種類結尾。
5. 復原／重做、搬移、複製貼上、搜尋：我建議前兩者第一版、後兩者延後（Raw pane 可暫代）。使用者決定：全部放進第一版。（定案，W14）細節由我補（搬移時的縮排、貼上的解析方式、搜尋預設不分大小寫的純文字），使用者確認定案。
6. 大檔案效能：confy 無前例（設定檔小）。決定五點：效能目標（10 MB XML：原生 1 秒、網頁 3 秒開檔，編輯 50 毫秒更新，benchmark 進 CI）、Snapshot 只帶可見範圍、復原只存每步變動、大檔即時檢查交給 O2／O3、超過 50 MB 先警告，串流列入 Watching。（定案，W15）
7. 解析器：需求是無損、純 Rust 可編 wasm、XML 寬鬆模式、位置對回節點、效能目標。決定：上述方案先暫定，O1 核准後、寫正式程式碼前做 spike 驗證（往返、wasm、10 MB 效能、Repair、HTML 與瀏覽器差異）；通過才定案，不通過就回頭換。（暫定，O4）
8. Trailing blanks：我先依使用者補充理解為行尾空白並提出四點；使用者發現 confy 的 trailing blank 指節點後的空行，問那種怎麼辦。結論：兩者獨立、都要規則。決定：兩種都寫進 spec，詞彙分成 Trailing whitespace 與 Trailing blank lines，避免「trailing blanks」混用。（定案，W16）
- Further Notes 逐項至此只剩「搜尋進階選項」一項開放。

## O1 精簡檢討（2026-11-30）

核准 O1 前，使用者要求自問：有沒有更聰明的實作捷徑？有沒有疊床架屋？我提出九點（皆為提案，逐項討論）：

1. 原文為唯一真相，所有操作走同一條編輯管線（替換 → 局部重新解析 → 比對預期的樹）。決定：採用，寫入 spec「Edit pipeline」，O4 驗收加入 10 MB 單次操作 50 毫秒。
2. XML 與 HTML 共用一個自寫 parser（兩種設定），取代 html5gum＋自建樹。決定：採用，O4 先做兩種設定，HTML 測試集過不了才退回 html5gum。
3. 插入新節點＝貼上片段（使用者輸入或範本）；Markdown 插入的就是 Markdown 文字。決定：採用，插入框依格式預填範本（XML／HTML `<tag></tag>`、Markdown 空段落），之後完全走貼上流程；不做依節點種類的表單。
4. 三個空的擴充點（宣告內文、值型別、方言）第一波先不建，只留欄位。決定：採用；方言預設包裹標籤改為核心內固定表；故事 35、85 移出（已由 W10、W12 追蹤）。
5. 方言偵測第一波只看副檔名，根元素／namespace 偵測延後。決定：採用；`.xml` 一律當一般 XML，故事 6 移出，glossary 定義保留完整順序。
6. 前置註解、行尾註解、節點後空行三條歸屬規則合成一個「節點的範圍」。決定：採用，命名 Extent（不沿用 confy 的 Block，因為含前置註解）；刪除、搬移、剪下用 Extent，複製、Remark、包裹只用節點本身；順帶統一剪下也帶走註解。
7. Raw view 與 Raw write 合成一個隨時可編輯的 Raw pane。決定：採用；內容等於文件時就是檢視，一打字就有未套用修改、出現 Apply／Cancel、對應暫停；glossary 移除 Raw view／Raw write。
8. 拿掉「Blank after」欄位與詳細面板的顯示空白開關。決定：兩項都拿掉；空白顯示開關只留在 Raw pane；故事 76 移出。
9. Repair 提案延後。決定：不延後，留在第一波——寬鬆解析已由 HTML 設定分攤，Repair 只多「寫成合法 XML」與產生差異。
- 九點檢討全部處理完畢。

## O2 銜接（2026-11-30）

- 決定：Format 是一般編輯操作，走 Edit pipeline，產生文字替換，預期樹與原樹只差空白，ID 全保留、可復原。Lint 不改文件，問題放進 Snapshot，以節點 ID 與原文位置標示。
- 使用者交代：O2 spec 寫完後先停住，不接著寫 O3，先處理 UI 構型與草圖（BACKLOG O5）。
- 決定：Lint 規則分兩類。單節點規則（標籤寫法、屬性重複等）每次編輯後只重跑改到的節點；全文件規則（如 ID 重複）延後到停止打字約 300 毫秒後才跑，不擋畫面更新。代價：全文件問題稍慢出現。
- 決定：Format 樣式第一波用每種 Dialect 的固定預設（縮排 2 格、屬性不換行等），只另讀 `.editorconfig` 的縮排與換行符；tagy 自己的設定檔與沿用原檔風格偵測列入 Watching（W17）。
- 決定：Format 不動清單（縮排、行尾空白都不改），固定寫在核心：XML 的 `xml:space="preserve"` 元素及其子樹、CDATA；HTML 的 `<pre>`、`<textarea>`、`<script>`、`<style>`；Markdown 的程式碼區塊與 Front matter。代價：使用者自訂保留空白元素第一波不能加。
- 決定：第一波 Lint 規則固定、不能個別關掉。單節點：屬性重複、XML 標籤大小寫不一致、HTML 已廢棄標籤、Markdown 標題跳級、行尾空白。全文件：ID 重複、文件內連結指向不存在的錨點。規則開關與自訂列入 Watching（W18）。
- 決定：Lint 一鍵修正第一波只給行尾空白、XML 標籤大小寫不一致、Markdown 標題跳級三條，修正走 Edit pipeline 可復原；屬性重複、ID 重複、錨點找不到只標出。
- 決定：Format 與 Lint 修正概念分開——Format 只動空白（改完的樹只差空白，可放心整份跑），Lint 修正會改內容、逐條由使用者決定。行尾空白修正直接呼叫 Format 的行尾空白程式，只套用該行，同樣避開不動清單；兩者都產生文字替換、走 Edit pipeline。
- 決定：與 11-27 O2 定案的五處對齊——(1) 樣式以今天為準，從檔案推斷併入 W17；(2) Markdown 第一波不做 Format，不動清單拿掉 Markdown 兩項；(3) 混合內容補進不動清單；(4) Lint 補回縮排不一致與 HTML 解析器自動修補兩條（單節點）；(5) 一鍵修正改為四條，加上縮排不一致（對子樹跑 Format）。
- O2 spec 草稿：`../spec/2026-11-30-format-and-lint.md`（Draft）。
- 決定（修正排序）：先處理 O2 spec 的 Further Notes，再依序 O3 → O4 → O5；取代「O2 後先做 O5」。
- 決定（Further Notes 1）：嚴重度三級，Lint 與 Validate 共用——error 只給 Validate；warning：重複屬性、重複 ID、缺錨點、HTML 自動修補；info：縮排、行尾空白、大小寫、廢棄標籤、標題跳級。收合節點顯示子樹最高級。
- 決定（Further Notes 2）：Format 保留 Trailing blank lines 原樣；壓縮選項併入 W17。
- 決定（Further Notes 3）：縮排不一致以檔案自身主要縮排單位為基準（只限這條規則）；一鍵修正仍跑 Format 樣式，單位可能不同，spec 註明。
- 決定（Further Notes 4）：標籤大小寫規則只適用 HTML（XML 大小寫不符無法解析）；XML 命名風格混用不在第一波。
- 決定（Further Notes 5）：廢棄標籤以 WHATWG Living Standard「Obsolete features」的 non-conforming 元素為準，寫死於核心；廢棄屬性不在第一波（W18）。O2 Further Notes 全數結清。
- O2 spec 已核准（2026-11-30）。下一步：O3（Validate）。

## O3 逐項（2026-11-30）

- 決定（schema 來源）：比照 confy，只看文件宣告；第一波只取宣告中的實際位置（DOCTYPE SYSTEM ID、`xsi:schemaLocation` 的位置部分、`xsi:noNamespaceSchemaLocation`），可為本機路徑或 URL。命名空間與 PUBLIC ID 只是名字，需 catalog 對照，放 Watching W19，使用者直覺應併入方言擴充層（W3）。
- 決定（schema 取得）：比照 confy 交接（Snapshot 帶取得請求 → host 讀檔或下載 → Intent 送回）；XSD include/import 與 DTD 外部實體多輪取齊後才驗證，相對路徑以引用它的 schema 位置為基準；開檔自動下載不詢問，同一 URL 單次開啟只下載一次，不寫磁碟快取；失敗（找不到、下載失敗、網頁 CORS）在 Problems list 顯示一筆 warning，不擋編輯。
- 決定（大檔即時性）：第一版 Validate 全部視為整份文件檢查，編輯停止約 300 ms 後背景整份重跑，不延遲畫面更新；結果出來前顯示上一輪結果；10 MB 驗證時間進 CI benchmark，XSD wasm 實驗一併量測；局部重查放 Watching W20。
- 決定（編輯輔助）：第一版 Validate 只驗證，不做 schema 輔助編輯（允許的子元素、屬性、列舉值選單），放 Watching W21，待 XSD crate 選定與 O5 畫面定案後再看。
- 決定（邊界情況）：(1) 宣告的實際位置改變才重新取得並重跑（比照 confy ADR 0007）；(2) 沒有樹（Repair 被拒、原文模式）不跑 Validate，Raw pane 有未 Apply 修改時暫停並顯示上一輪結果；(3) 問題掛在出錯節點，缺少必要子元素時掛父 Element；(4) schema 本身無法解析或不合法時，Problems list 一筆 warning，不跑驗證、不擋編輯。
- 決定（XSD 實驗）：併入 O4 spike，共用 fixture 與 benchmark；驗收加上選定可編 wasm、錯誤能對回節點的 XSD crate，並量 10 MB 整份驗證時間（W20 依據）。O3 spec 只寫「由 O4 選定」。O3 逐項討論結束，下一步寫 O3 spec。
- 決定（精簡 1，修訂 O2）：Lint 與 Validate 共用一套排程：所有規則編輯停止約 300 ms 後背景整份檢查，結果出來前顯示上一輪；刪除 node-local/document-wide 分類、50 ms 要求與增量測試；benchmark 改量 10 MB 整份 Lint；W20 擴為兩者的局部重查。接受標記晚約 300 ms 出現。
- 決定（精簡 2，修訂 O2）：刪除縮排與 Trailing whitespace 兩條 Lint 規則及其 Lint fix；空白一律交給 Format，Raw pane 顯示空白開關（W16）負責看見；Lint 剩 7 條結構與內容規則，O2 user story 由 40 減為 36。
- 決定（精簡 3，修訂 O3）：DTD 不自寫驗證器，改為解析 DTD 後轉成等價 XSD，交同一個 XSD crate 驗證；O4 spike 以 XHTML 1.0 Strict 與 DocBook 4.5 驗證可行性並列出無法轉換的寫法；失敗則 DTD 退回 Watching，不回到自寫驗證器。
- 決定（精簡 4，修訂 O3）：取得規則收斂為兩條：(1) 每次提交後重讀宣告，缺少的資源以通用「資源請求」交接向 host 要（schema、include/import、DTD 外部實體皆同，多輪）；(2) 同一位置單次開啟只取得一次。「位置變了才重新取得」由此自然成立，不另立規則。`.editorconfig` 維持 O2 開檔時由 host 傳入。
- 決定（精簡 5，修訂 O2）：文件的 Validate 有成功跑時，Lint 跳過「重複 ID」整條規則，避免重複回報；schema 缺失或壞掉時照常檢查。精確版（只跳過 schema 定為 ID 型別的屬性）放 Watching W22。精簡檢討 5 點全部處理完畢。
- O3 spec 草稿已寫：`docs/spec/2026-11-30-validate.md`（Status: Draft，29 則 user story），待審。
- 決定（O3 spec 補充）：文件宣告的相對位置以文件位置為基準；取得失敗或 schema 壞掉的 warning 掛在根 Element；所有資源到齊才驗證，缺一個就整份不驗證，不做部分驗證。
- O3 spec 核准（2026-11-30）。下一步：O4。
- 決定（三份 spec 對齊，2026-11-30）：O1 更新 Trailing whitespace 段（不 lint、空行保留）、Performance 段（Lint/Validate 背景 300 ms）、Load 收文件位置與 .editorconfig、Snapshot 含 Problems 與 Resource requests、Intent 清單加 resource loaded。內部 DTD 子集另議。
- 決定（O3 內部 DTD 子集，2026-11-30）：內部子集算文件宣告的 schema；單獨存在也 Validate；與 SYSTEM ID 並存時依 XML 規格合併後一起轉 XSD；不需 Resource request。
