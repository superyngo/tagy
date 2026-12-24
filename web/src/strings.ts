// Every text of the page. Reasons for a refusal come from the core.

export const STRINGS = {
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
  cdata: "CDATA",

  search: "Search",
  previousMatch: "Previous match",
  nextMatch: "Next match",
  filter: "Filter",
  filterTitle: "Show only matches and their ancestors",
  hideComments: "Hide comments",
  notSearched: "nothing searched for yet: / searches",

  dropHere: "Drop an XML file here",
  dropToOpen: "Drop to open",
  openFile: "Open a file",
  example: "Try an example",
  staysHere: "The file stays on this device.",

  opening: (name: string) => `opening ${name}…`,
  opened: (name: string) => `opened ${name}`,
  notOpened: (name: string, reason: string) => `${name} was not opened: ${reason}`,
  UnrecognizedExtension: "only .xml files open for now",
  NotUtf8: "it is not a UTF-8 file",
  notWellFormed: (line: number, reason: string) =>
    `line ${line}: ${reason}. This page cannot open a file with errors yet; tagy in the terminal can.`,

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
  changesLost: (reason: string) => `${reason}. Changes since the last save are lost.`,
  changesKept: (reason: string) => `${reason}. Changes since the last save can still be saved as a copy.`,
  reload: "Reload",

  keys: "Keys",
  close: "Close",
} as const;

export const KEYS: [key: string, does: string][] = [
  ["↑ ↓  k j", "move"],
  ["PgUp PgDn  Home End  g G", "a page up, down; first, last"],
  ["→ l", "open; if open, go to the first child"],
  ["← h", "close; if closed, go to the parent"],
  ["space", "open or close"],
  ["backspace", "go to the parent"],
  ["i", "hide or show the Detail panel"],
  ["/  ctrl+f", "search the tree"],
  ["n  N", "next, previous match"],
  ["f", "show only matches and their ancestors, or all"],
  ["C", "hide or show all comments"],
  ["esc", "end the search"],
  ["d  del", "delete"],
  ["z  ctrl+z", "undo"],
  ["y  ctrl+shift+z", "redo"],
  ["w  ctrl+s", "save"],
  ["ctrl+o", "open a file"],
  ["?", "this list"],
];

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
