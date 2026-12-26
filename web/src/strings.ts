// Every text of the page, in each language. Reasons for a refusal come from the core.
// The Chinese words are those of docs/reference/words-zh-tw.md.

export type Language = "en" | "zh-TW";

const ENGLISH = {
  app: "tagy",
  open: "Open",
  save: "Save",
  undo: "Undo",
  redo: "Redo",
  unsaved: "not saved yet",
  nothingToSave: "nothing to save",
  nothingToUndo: "nothing to undo",
  nothingToRedo: "nothing to redo",

  documentTree: "Document tree",
  detailPanel: "Detail panel",
  detailBorder: "Drag to resize the Detail panel, double-click to reset",
  breadcrumb: "Breadcrumb",
  tag: "tag",
  name: "name",
  text: "text",
  comment: "comment",
  declaration: "declaration",
  addAttribute: "+ Attribute",
  cdata: "CDATA",

  insert: "Insert",
  After: "after",
  Inside: "inside",
  Before: "before",
  wrap: "Wrap",
  wrapIn: "in a tag",
  menu: {
    insert: "Insert…",
    wrap: "Wrap in a tag…",
    unwrap: "Unwrap",
    remark: "Turn into a comment",
    unremark: "Turn back from a comment",
    up: "Move up",
    down: "Move down",
    cut: "Cut",
    copy: "Copy",
    paste: "Paste",
    delete: "Delete",
    editValue: "Edit the value",
    edit: "Edit",
    rename: "Rename",
  },
  selected: (count: number) => `${count} selected`,
  nodes: (count: number) => `${count} Nodes`,
  oneNodeOnly: "this works with one Node only, and several are selected",
  copied: "copied",
  wasCut: "cut: v inserts it",
  copiedHere: "only v inside this page can insert it: the browser did not allow more",
  nothingCopied: "nothing copied yet: c copies a Node",

  format: "Format",
  formatDocument: "Format the document (F)",
  formatted: "formatted",
  nothingToFormat: "nothing to format",

  severity: { Info: "Note", Warning: "Warning", Error: "Error" },
  problems: "Problems",
  problemCount: (count: number) => `${count} ${count === 1 ? "Problem" : "Problems"} (p)`,
  noProblems: "no Problems",
  closeProblems: "Close the list (esc)",
  fix: "Fix",
  fixTitle: "Fix this Problem (m)",

  expandAll: "Expand all (9)",
  collapseAll: "Collapse all (0)",
  search: "Search",
  previousMatch: "Previous match",
  nextMatch: "Next match",
  filter: "Filter",
  filterTitle: "Show only matches and their ancestors",
  hideComments: "Hide comments",
  notSearched: "nothing searched for yet: / searches",

  dropHere: "Drop an XML, HTML or Markdown file here",
  dropToOpen: "Drop to open",
  openFile: "Open a file",
  example: "Try an example",
  staysHere: "The file stays on this device.",

  opening: (name: string) => `opening ${name}…`,
  opened: (name: string) => `opened ${name}`,
  notOpened: (name: string, reason: string) => `${name} was not opened: ${reason}`,
  UnrecognizedExtension: "only XML, HTML and Markdown files open, such as .xml, .svg, .html and .md",
  NotUtf8: "it is not a UTF-8 file",

  view: "View",
  tree: "Tree",
  textView: "Text",
  rawPane: "Raw pane",
  whitespace: "Whitespace",
  whitespaceTitle: "Show the spaces and tabs at line ends",
  changed: "changed",
  apply: "Apply",
  applied: "applied",
  applyChanges: "Apply your changes?",
  shownAfter: "The tree shows them only after that.",
  keepTyping: "Keep typing",
  drop: "Drop",
  noTree: "there is no tree yet: the text is empty or has errors",
  noSearchInText: "the search works in the tree: esc goes there",
  differed: "the text was not the same as in the core and is shown again; check it, then apply once more",

  theText: "the text",
  notWellFormed: (name: string) => `${name} is not well-formed`,
  changesFor: (errors: number) => `${errors} ${errors === 1 ? "error" : "errors"} and the proposed changes`,
  changes: "Proposed changes",
  accept: "Accept",
  decline: "Decline",
  accepted: "changes accepted",
  answerFirst: "accept or decline the changes first",

  saved: "saved",
  downloaded: "saved as a download",
  notSaved: "Not saved",
  saveNotAllowed: "The browser was not allowed to write to the file. Save again to be asked again, or save a copy.",
  saveCopy: "Save a copy",

  saveChanges: "Save the changes?",
  hasChanges: (name: string) => `${name} has unsaved changes.`,
  stay: "Stay",
  discard: "Discard",
  overwriteFile: "Overwrite the file?",
  changedOutside: (name: string) => `Another program changed ${name} since it was opened.`,
  overwrite: "Overwrite",
  cancel: "Cancel",
  largeFile: "Large file",
  isLarge: (name: string, size: number) => `${name} is ${Math.round(size / 1e6)} MB. Opening it may be slow.`,
  openAnyway: "Open anyway",
  savedAsDownload: "Saved as a download",
  cannotWrite: "This browser cannot write to the file you opened. The original is unchanged.",
  cannotWriteHere:
    "Over http the browser cannot write to the file you opened; over https it may. The original is unchanged.",
  ok: "OK",

  stopped: "tagy has stopped",
  stoppedBy: (reason: string) => `${reason}.`,
  changesLost: (reason: string) => `${reason}. Changes since the last save are lost.`,
  changesKept: (reason: string) => `${reason}. Changes since the last save can still be saved as a copy.`,
  reload: "Reload",

  keys: "Keys",
  language: "Language",
  close: "Close",
  source: "Source code",
};

/** What English has and Chinese has not does not compile. */
export type Texts = typeof ENGLISH;

const CHINESE: Texts = {
  app: "tagy",
  open: "開啟",
  save: "存檔",
  undo: "復原",
  redo: "重做",
  unsaved: "尚未存檔",
  nothingToSave: "沒有需要存檔的修改",
  nothingToUndo: "沒有可以復原的動作",
  nothingToRedo: "沒有可以重做的動作",

  documentTree: "文件樹",
  detailPanel: "詳細資料",
  detailBorder: "拖曳可調整詳細資料的寬度，按兩下恢復原本寬度",
  breadcrumb: "路徑",
  tag: "標籤",
  name: "名稱",
  text: "文字",
  comment: "註解",
  declaration: "宣告",
  addAttribute: "+ 屬性",
  cdata: "CDATA",

  insert: "插入",
  After: "到後面",
  Inside: "到裡面",
  Before: "到前面",
  wrap: "包進標籤",
  wrapIn: "",
  menu: {
    insert: "插入…",
    wrap: "包進標籤…",
    unwrap: "拆掉外層標籤",
    remark: "轉成註解",
    unremark: "從註解還原",
    up: "上移",
    down: "下移",
    cut: "剪下",
    copy: "複製",
    paste: "貼上",
    delete: "刪除",
    editValue: "編輯值",
    edit: "編輯",
    rename: "改名",
  },
  selected: (count) => `已選取 ${count} 個`,
  nodes: (count) => `${count} 個節點`,
  oneNodeOnly: "這個動作一次只能用在一個節點，現在選取了多個",
  copied: "已複製",
  wasCut: "已剪下：按 v 貼上",
  copiedHere: "只能在這個頁面裡按 v 貼上：瀏覽器不允許複製到外面",
  nothingCopied: "還沒有複製任何東西：按 c 複製節點",

  format: "整理",
  formatDocument: "整理整份文件 (F)",
  formatted: "已整理",
  nothingToFormat: "沒有需要整理的地方",

  severity: { Info: "提示", Warning: "警告", Error: "錯誤" },
  problems: "問題",
  problemCount: (count) => `${count} 個問題 (p)`,
  noProblems: "沒有問題",
  closeProblems: "關閉清單 (esc)",
  fix: "修正",
  fixTitle: "修正這個問題 (m)",

  expandAll: "全部展開 (9)",
  collapseAll: "全部收合 (0)",
  search: "搜尋",
  previousMatch: "上一個符合項目",
  nextMatch: "下一個符合項目",
  filter: "篩選",
  filterTitle: "只顯示符合項目和它們的上層",
  hideComments: "隱藏註解",
  notSearched: "還沒有搜尋：按 / 搜尋",

  dropHere: "把 XML、HTML 或 Markdown 檔案拖到這裡",
  dropToOpen: "放開即可開啟",
  openFile: "開啟檔案",
  example: "試用範例",
  staysHere: "檔案只會留在這台裝置上。",

  opening: (name) => `正在開啟 ${name}…`,
  opened: (name) => `已開啟 ${name}`,
  notOpened: (name, reason) => `沒有開啟 ${name}：${reason}`,
  UnrecognizedExtension: "只能開啟 XML、HTML 和 Markdown 檔，例如 .xml、.svg、.html 和 .md",
  NotUtf8: "不是 UTF-8 檔案",

  view: "檢視",
  tree: "文件樹",
  textView: "文字",
  rawPane: "原始文字",
  whitespace: "空白字元",
  whitespaceTitle: "顯示行尾的空格和 tab",
  changed: "已修改",
  apply: "套用",
  applied: "已套用",
  applyChanges: "要套用修改嗎？",
  shownAfter: "套用後，文件樹才會顯示這些修改。",
  keepTyping: "繼續輸入",
  drop: "捨棄",
  noTree: "還沒有文件樹：文字是空的，或有錯誤",
  noSearchInText: "搜尋要在文件樹裡使用：按 esc 回到文件樹",
  differed: "畫面上的文字和 tagy 內部的不一致，已重新顯示；請檢查後再套用一次",

  theText: "文字",
  notWellFormed: (name) => `${name} 語法有誤`,
  changesFor: (errors) => `${errors} 個錯誤和建議的修改`,
  changes: "建議的修改",
  accept: "接受",
  decline: "拒絕",
  accepted: "已接受修改",
  answerFirst: "請先接受或拒絕建議的修改",

  saved: "已存檔",
  downloaded: "已下載存檔的副本",
  notSaved: "沒有存檔",
  saveNotAllowed: "瀏覽器沒有取得寫入檔案的權限。再存檔一次會重新詢問，也可以另存副本。",
  saveCopy: "另存副本",

  saveChanges: "要存檔嗎？",
  hasChanges: (name) => `${name} 有尚未存檔的修改。`,
  stay: "留下",
  discard: "捨棄",
  overwriteFile: "要覆寫檔案嗎？",
  changedOutside: (name) => `${name} 開啟後已被其他程式修改。`,
  overwrite: "覆寫",
  cancel: "取消",
  largeFile: "檔案很大",
  isLarge: (name, size) => `${name} 有 ${Math.round(size / 1e6)} MB，開啟可能會很慢。`,
  openAnyway: "仍要開啟",
  savedAsDownload: "已下載存檔的副本",
  cannotWrite: "這個瀏覽器無法寫入你開啟的檔案。原本的檔案沒有改變。",
  cannotWriteHere: "用 http 連線時，瀏覽器無法寫入你開啟的檔案；用 https 也許可以。原本的檔案沒有改變。",
  ok: "確定",

  stopped: "tagy 已停止",
  stoppedBy: (reason) => `${reason}。`,
  changesLost: (reason) => `${reason}。上次存檔後的修改已經遺失。`,
  changesKept: (reason) => `${reason}。上次存檔後的修改還可以另存副本。`,
  reload: "重新載入",

  keys: "按鍵",
  language: "語言",
  close: "關閉",
  source: "原始碼",
};

export const TEXTS: Record<Language, Texts> = { en: ENGLISH, "zh-TW": CHINESE };

/** Each key, and what it does in each language. */
export const KEYS: ({ key: string } & Record<Language, string>)[] = [
  { key: "↑ ↓  k j", en: "move; in the Detail panel, choose a line", "zh-TW": "移動；在詳細資料裡是選擇一行" },
  {
    key: "shift+↑  shift+↓  shift+click",
    en: "select several Nodes side by side",
    "zh-TW": "選取多個相鄰的節點",
  },
  { key: "PgUp PgDn  Home End  g G", en: "a page up, down; first, last", "zh-TW": "上一頁、下一頁；第一個、最後一個" },
  { key: "→ l", en: "open; if open, go to the first child", "zh-TW": "展開；已展開時到第一個子節點" },
  { key: "← h", en: "close; if closed, go to the parent", "zh-TW": "收合；已收合時到上一層" },
  { key: "space", en: "open or close", "zh-TW": "展開或收合" },
  { key: "9  0", en: "open all; close all, up to the first level", "zh-TW": "全部展開；全部收合，留下第一層" },
  { key: "1  2", en: "open one more level; close one level", "zh-TW": "多展開一層；收合一層" },
  { key: "backspace", en: "go to the parent", "zh-TW": "到上一層" },
  { key: "tab  esc", en: "go to the Detail panel; back", "zh-TW": "到詳細資料；回來" },
  { key: "i", en: "hide or show the Detail panel", "zh-TW": "隱藏或顯示詳細資料" },
  { key: "enter  e", en: "edit", "zh-TW": "編輯" },
  { key: "a", en: "insert a Node; in the Detail panel, add an Attribute", "zh-TW": "插入節點；在詳細資料裡是新增屬性" },
  { key: "d  del", en: "delete", "zh-TW": "刪除" },
  { key: "p", en: "go to the list of Problems; there, esc closes it", "zh-TW": "到問題清單；在清單裡按 esc 關閉" },
  { key: "m", en: "in the list of Problems, fix the chosen one", "zh-TW": "在問題清單裡：修正選取的問題" },
  { key: "n", en: "in the Detail panel, rename the Attribute", "zh-TW": "在詳細資料裡：把屬性改名" },
  { key: "K  J", en: "move the Node up, down", "zh-TW": "把節點上移、下移" },
  {
    key: "drag  esc",
    en: "drag a row with the mouse to move the Node; stop",
    "zh-TW": "用滑鼠拖曳一列可搬移節點；取消拖曳",
  },
  { key: "t  T", en: "wrap in a tag; unwrap", "zh-TW": "包進標籤；拆掉外層標籤" },
  { key: "r", en: "turn into a comment, or back", "zh-TW": "轉成註解，或從註解還原" },
  { key: "F  =", en: "format the whole document; the selected Nodes", "zh-TW": "整理整份文件；整理選取的節點" },
  { key: "X  c  v", en: "cut, copy; insert what was cut or copied", "zh-TW": "剪下、複製；插入剪下或複製的內容" },
  {
    key: "ctrl+x  ctrl+c  ctrl+v",
    en: "cut, copy; insert what was copied anywhere",
    "zh-TW": "剪下、複製；插入在任何地方複製的內容",
  },
  { key: "/  ctrl+f", en: "search the tree", "zh-TW": "搜尋文件樹" },
  { key: "n  N", en: "next, previous match", "zh-TW": "下一個、上一個符合項目" },
  { key: "f", en: "show only matches and their ancestors, or all", "zh-TW": "只顯示符合項目和它們的上層，或全部顯示" },
  { key: "C", en: "hide or show all comments", "zh-TW": "隱藏或顯示所有註解" },
  { key: "esc", en: "end the search", "zh-TW": "結束搜尋" },
  { key: "z  ctrl+z", en: "undo", "zh-TW": "復原" },
  { key: "y  ctrl+shift+z", en: "redo", "zh-TW": "重做" },
  { key: "w  ctrl+s", en: "save; in the text, apply and save", "zh-TW": "存檔；在原始文字裡是套用並存檔" },
  { key: "x", en: "show the text", "zh-TW": "顯示原始文字" },
  { key: "esc", en: "in the text, back to the tree", "zh-TW": "在原始文字裡：回到文件樹" },
  { key: "a  d", en: "accept, decline the proposed changes", "zh-TW": "接受、拒絕建議的修改" },
  { key: "ctrl+o", en: "open a file", "zh-TW": "開啟檔案" },
  { key: "enter  esc", en: "while typing: keep, cancel", "zh-TW": "輸入時：儲存、取消" },
  { key: "shift+enter", en: "while typing: new line", "zh-TW": "輸入時：換行" },
  { key: "tab", en: "while inserting: after, inside, before", "zh-TW": "插入時：到後面、到裡面、到前面" },
  { key: "?", en: "this list", "zh-TW": "這份清單" },
];

/** On this device. */
const CHOSEN = "tagy.language";

/** What was chosen, or else the first language of the browser that is here. Any Chinese is this one. */
function firstLanguage(): Language {
  let chosen: string | null = null;
  try {
    chosen = localStorage.getItem(CHOSEN);
  } catch {
    // Nothing is remembered, then.
  }
  for (const name of [chosen, ...navigator.languages]) {
    if (/^zh\b/i.test(name ?? "")) return "zh-TW";
    if (/^en\b/i.test(name ?? "")) return "en";
  }
  return "en";
}

/** The language of the page, and its texts. */
export let language = firstLanguage();
export let STRINGS = TEXTS[language];

/** What is on the page already is written again by `rewrite` of dom.ts. */
export function setLanguage(next: Language): void {
  language = next;
  STRINGS = TEXTS[next];
  try {
    localStorage.setItem(CHOSEN, next);
  } catch {
    // Not remembered, then.
  }
}

export const EXAMPLE = `<?xml version="1.0" encoding="UTF-8"?>
<!-- a small example -->
<catalog>
  <book id="b1" lang="en">
    <title>Example</title>
    <price currency="USD">10.00</price>
    <empty/>
    <notes><![CDATA[raw <markup> inside]]></notes>
  </book> <!-- first print -->
  <book id="b2" lang="zh">
    <title>範例</title>
    <price currency="TWD">300</price>
  </book>
</catalog>
`;
