// The page. It draws the Snapshot and sends Intents; what is allowed, the core decides.

import { open, type Session, start } from "./core.ts";
import { drawDetail, type Part, partsOf } from "./detail.ts";
import { ask, showKeys } from "./dialog.ts";
import {
  button,
  chip,
  el,
  iconButton,
  inEachLanguage,
  problemMark,
  rewrite,
  setOff,
  titleButton,
  toolButton,
  viewButton,
} from "./dom.ts";
import { Drag } from "./drag.ts";
import { download, dropped, launched, OpenFile, pick, type PickedFile } from "./files.ts";
import { Field, type Target } from "./field.ts";
import { onKey } from "./keys.ts";
import { type Item, showMenu } from "./menu.ts";
import { ProblemList } from "./problems.ts";
import { Raw } from "./raw.ts";
import { RepairView } from "./repair.ts";
import { EXAMPLE, type Language, language, setLanguage, STRINGS } from "./strings.ts";
import { label, Tree } from "./tree.ts";
import type { Crumb, Intent, LoadError, NodeId, Selection, Snapshot } from "./types.ts";

/** A file above this many bytes is asked about first. */
const LARGE = 50_000_000;
/** The first Breadcrumb parts and the last ones are shown, for a deep Node. */
const CRUMBS = 6;
/** Pixels: the least of each side of the border, and the Detail panel at first. */
const LEAST_DETAIL = 160;
const LEAST_TREE = 240;
const DETAIL = 288;
/** The document is checked when nothing was done for so many milliseconds. */
const REST = 300;

let session: Session | null = null;
let file: OpenFile | null = null;
let snapshot: Snapshot | null = null;
/** Something is being opened, saved or asked: nothing else can start. */
let busy = false;
let toldOfDownload = false;
let hasStopped = false;
/** The Problems list is wanted; the text and, on a phone, a field take its place. */
let listOpen = false;
/** What is being typed, where in the Detail panel, and what had the focus before. */
let field: { box: Field; part: Part | null; from: HTMLElement; attributeNext: boolean } | null = null;
/** Of the parts of the Detail panel. */
let chosen = 0;
let copied: string | null = null;
/** For a `copy` event that the page itself asked for. */
let giving: string | null = null;
let view: "tree" | "text" | "repair" = "tree";
/** While the text is shown. */
let raw: Raw | null = null;
/** Told when the changes are accepted or declined, by what waits for that. */
let answered: ((accepted: boolean) => void) | null = null;
/** The bottom row tells the error of the caret's line. */
let showsReason = false;
/** Of the next check. */
let rest: ReturnType<typeof setTimeout> | undefined;
const ready = start();

// --- The window

const name = el("span", { class: "truncate pr-1 text-body font-semibold text-text" });
const unsavedMark = el("span", {
  class: "shrink-0 text-caption text-accent",
  role: "img",
  "aria-label": () => STRINGS.unsaved,
  title: () => STRINGS.unsaved,
}, "●");
const openButton = toolButton(() => STRINGS.open);
const saveButton = toolButton(() => STRINGS.save);
const undoButton = toolButton(() => STRINGS.undo);
const redoButton = toolButton(() => STRINGS.redo);
const keysButton = toolButton("?");
const treeButton = viewButton(() => STRINGS.tree);
const textButton = viewButton(() => STRINGS.textView);
const header = el(
  "header",
  // On a phone it is tighter, so that the file's name keeps some room.
  { class: "flex h-9 shrink-0 items-center gap-1 border-b border-border bg-surface px-2 max-sm:gap-0 max-sm:px-1" },
  name,
  unsavedMark,
  el("span", { class: "w-2 shrink-0 max-sm:w-1" }),
  openButton,
  saveButton,
  el("span", { class: "mx-1 h-4 w-px shrink-0 bg-border max-sm:mx-0.5" }),
  undoButton,
  redoButton,
  el("span", { class: "flex-1" }),
  el(
    "span",
    {
      role: "group",
      "aria-label": () => STRINGS.view,
      class: "inline-flex shrink-0 overflow-hidden rounded-control border border-border text-label leading-5",
    },
    treeButton,
    textButton,
  ),
  keysButton,
);
for (const each of [openButton, saveButton, undoButton, redoButton, keysButton]) each.classList.add("max-sm:px-1.5");

const breadcrumb = el("nav", {
  "aria-label": () => STRINGS.breadcrumb,
  class: "flex h-6 shrink-0 items-center gap-1 overflow-hidden border-b border-border bg-surface px-2 text-label",
});

const searchInput = el("input", {
  type: "text",
  placeholder: () => STRINGS.search,
  "aria-label": () => STRINGS.search,
  autocomplete: "off",
  autocapitalize: "off",
  spellcheck: "false",
  class:
    "min-w-0 flex-1 rounded-control border border-border bg-panel px-1.5 py-0.5 text-text outline-offset-1 outline-accent placeholder:text-dim focus-visible:outline-2",
});
const matchCount = el("span", { class: "shrink-0 text-micro text-muted" });
const previousButton = toolButton("▴");
const nextButton = toolButton("▾");
const filterChip = chip(() => STRINGS.filter);
const commentsChip = chip(() => STRINGS.hideComments);
const searchBar = el(
  "div",
  {
    role: "search",
    class: "flex shrink-0 items-center gap-1 border-b border-border bg-surface px-1 py-1 text-label",
  },
  searchInput,
  matchCount,
  previousButton,
  nextButton,
  filterChip,
  commentsChip,
);

const formatButton = titleButton(() => STRINGS.format, () => STRINGS.formatDocument);
// Two arrows each, as one alone means the previous or next match.
const expandButton = iconButton(() => STRINGS.expandAll, "M7 6l5 5 5-5M7 13l5 5 5-5");
const collapseButton = iconButton(() => STRINGS.collapseAll, "M7 11l5-5 5 5M7 18l5-5 5 5");
const tree = new Tree((from, to) => session!.snapshot(from, to));
const detail = el("div", {
  tabindex: 0,
  "aria-label": () => STRINGS.detailPanel,
  role: "listbox",
  class: "group/detail min-h-0 flex-1 overflow-auto bg-panel p-1 outline-none",
});
const detailPanel = el("div", { class: "flex min-h-0 flex-1 flex-col" }, title(() => STRINGS.detailPanel), detail);
const border = el("div", {
  role: "separator",
  tabindex: 0,
  "aria-orientation": "vertical",
  "aria-label": () => STRINGS.detailBorder,
  title: () => STRINGS.detailBorder,
  class:
    "absolute inset-y-0 left-0 w-1.5 cursor-col-resize touch-none outline-accent hover:bg-hover focus-visible:outline-2 max-sm:hidden",
});
const side = el(
  "aside",
  { class: "relative flex shrink-0 flex-col border-l border-border max-sm:h-32 max-sm:border-t max-sm:border-l-0" },
  detailPanel,
  border,
);
const panes = el(
  "main",
  { class: "flex min-h-0 flex-1 max-sm:flex-col" },
  el(
    "section",
    { class: "flex min-h-0 min-w-0 flex-1 flex-col" },
    title(() => STRINGS.documentTree, formatButton, expandButton, collapseButton),
    searchBar,
    tree.element,
  ),
  side,
);

const problems = new ProblemList((from, to) => session!.problems(from, to));

const whitespaceChip = chip(() => STRINGS.whitespace);
const changedMark = el("span", {}, () => STRINGS.changed);
const caretPlace = el("span", { class: "font-mono font-normal" });
const cancelButton = button(() => STRINGS.cancel, "secondary");
const applyButton = button(() => STRINGS.apply, "primary");
const applyBar = el(
  "div",
  { class: "flex shrink-0 justify-end gap-2 border-t border-border bg-surface p-2" },
  cancelButton,
  applyButton,
);
const rawText = el("div", { class: "min-h-0 flex-1 bg-panel" });
const rawPane = el(
  "main",
  { class: "flex min-h-0 flex-1 flex-col", hidden: true },
  el(
    "div",
    {
      class:
        "flex shrink-0 items-center gap-3 border-b border-border bg-surface px-2 py-0.5 text-micro font-semibold text-muted",
    },
    el("h2", { class: "flex-1 tracking-wide uppercase" }, () => STRINGS.rawPane),
    whitespaceChip,
    changedMark,
    caretPlace,
  ),
  rawText,
  applyBar,
);
const repair = new RepairView((from, to) => session!.snapshot(from, to));
repair.element.hidden = true;

const startButton = button(() => STRINGS.openFile, "primary");
const exampleButton = button(() => STRINGS.example, "secondary");
const PANEL = "flex flex-1 flex-col items-center justify-center gap-3 rounded-panel border border-dashed p-4";
const startPage = el(
  "main",
  { class: "flex min-h-0 flex-1 p-4" },
  el(
    "div",
    { class: `${PANEL} border-border` },
    el("span", { class: "text-center text-title font-semibold" }, () => STRINGS.dropHere),
    el("div", { class: "flex flex-wrap justify-center gap-2" }, exampleButton, startButton),
    el("span", { class: "text-center text-label text-muted" }, () => STRINGS.staysHere),
  ),
);
const dropPage = el(
  "div",
  { class: "pointer-events-none fixed inset-0 z-10 flex bg-panel p-4", hidden: true },
  el(
    "div",
    { class: `${PANEL} border-accent bg-selected text-title font-semibold text-accent` },
    () => STRINGS.dropToOpen,
  ),
);

const status = el("div", {
  role: "status",
  class: "peer flex min-w-0 flex-1 items-center gap-2 empty:flex-none",
});
/** The message of a Problem that its list cuts. What `status` says goes before it. */
const wholeProblem = el("div", {
  "data-whole": true,
  "aria-hidden": "true",
  class: "min-w-0 flex-1 wrap-anywhere empty:hidden peer-[:not(:empty)]:hidden",
});
const problemsButton = el("button", {
  type: "button",
  hidden: true,
  class:
    "ml-auto inline-flex h-5 shrink-0 items-center gap-1 rounded-control px-1.5 text-text outline-offset-1 outline-accent hover:bg-hover focus-visible:outline-2 aria-expanded:bg-selected",
});
const bottomRow = el(
  "div",
  {
    class:
      "flex min-h-7 shrink-0 items-center gap-2 border-t border-border bg-surface px-2 py-0.5 text-label text-muted",
  },
  status,
  wholeProblem,
  problemsButton,
);

inEachLanguage(() => {
  document.documentElement.lang = language;
  keysButton.setAttribute("aria-label", STRINGS.keys);
  previousButton.setAttribute("aria-label", STRINGS.previousMatch);
  nextButton.setAttribute("aria-label", STRINGS.nextMatch);
  filterChip.title = STRINGS.filterTitle;
  whitespaceChip.title = STRINGS.whitespaceTitle;
});

function title(text: () => string, ...buttons: HTMLElement[]): HTMLElement {
  return el(
    "div",
    { class: "flex shrink-0 items-center gap-1 border-b border-border bg-surface px-2 py-1 text-micro" },
    el("h2", { class: "min-w-0 flex-1 truncate font-semibold tracking-wide text-muted uppercase" }, text),
    ...buttons,
  );
}

// --- Drawing

/** Takes a new Snapshot and draws all. `follow`: see `Tree.refresh`. */
function refresh(follow = false): void {
  if (!session || !file) return;
  const before = snapshot?.selection?.id;
  snapshot = view === "tree" ? tree.refresh(follow) : session.snapshot(0, 0);
  const { selection, search, unsaved } = snapshot;
  drawProblems();
  restart();

  name.textContent = file.name;
  document.title = `${unsaved ? "● " : ""}${file.name} — ${STRINGS.app}`;
  unsavedMark.hidden = !unsaved;
  setOff(saveButton, unsaved ? null : STRINGS.nothingToSave);
  setOff(undoButton, snapshot.can_undo ? null : STRINGS.nothingToUndo);
  setOff(redoButton, snapshot.can_redo ? null : STRINGS.nothingToRedo);
  setOff(treeButton, snapshot.raw?.has_tree === false ? STRINGS.noTree : null);
  setOff(textButton, null);
  if (view === "repair") {
    for (const off of [saveButton, undoButton, redoButton, treeButton, textButton]) setOff(off, STRINGS.answerFirst);
  }
  treeButton.setAttribute("aria-pressed", String(view === "tree"));
  textButton.setAttribute("aria-pressed", String(view !== "tree"));
  breadcrumb.hidden = view === "repair" || snapshot.raw?.has_tree === false;

  breadcrumb.replaceChildren(...drawBreadcrumb(selection ? pathOf(selection) : []));

  if (raw && snapshot.raw) {
    whitespaceChip.setAttribute("aria-pressed", String(snapshot.raw.whitespace_shown));
    changedMark.hidden = applyBar.hidden = !snapshot.raw.changed;
    caretPlace.textContent = raw.place;
    if (showsReason || raw.reason) clearStatus();
    return;
  }
  if (view === "repair") return;

  // What is being typed is the newer one.
  if (document.activeElement !== searchInput) searchInput.value = search?.text ?? "";
  matchCount.textContent = `${search?.current == null ? 0 : search.current + 1}/${search?.total ?? 0}`;
  const noMatch = search?.total ? null : STRINGS.notSearched;
  setOff(previousButton, noMatch);
  setOff(nextButton, noMatch);
  filterChip.setAttribute("aria-pressed", String(search?.filter ?? false));
  commentsChip.setAttribute("aria-pressed", String(snapshot.comments_hidden));

  if (selection?.id !== before) {
    chosen = 0;
    detail.scrollTop = 0;
  }
  // Drawn again, a field would lose its focus and the letters of an input method.
  if (!field) showDetail();
}

/** Their number, and the list when it is open. */
function drawProblems(): void {
  const { problems: { total, worst, current }, selection } = snapshot!;
  problemsButton.hidden = view !== "tree" || total === 0;
  problemsButton.replaceChildren(problemMark(worst ?? "Warning"), String(total));
  problemsButton.title = STRINGS.problemCount(total);
  problemsButton.setAttribute("aria-label", problemsButton.title);
  if (total === 0) listOpen = false;
  problemsButton.setAttribute("aria-expanded", String(listOpen));
  drawWidth();
  problems.draw(total, current, selection?.id ?? null);
  wholeProblem.textContent = problems.cut;
}

/** Checks the document once nothing is done for a moment. */
function restart(): void {
  clearTimeout(rest);
  if (view === "tree" && snapshot?.problems.check_due && !drag.active) rest = setTimeout(check, REST);
}

/** Leaves the Detail panel alone: it stays the same, and text may be marked in it. */
function check(): void {
  clearTimeout(rest);
  if (hasStopped || view !== "tree") return;
  session!.dispatch("Lint");
  // The page has only the file that was opened, not the DTD beside it.
  while ((snapshot = tree.refresh()).resource_request !== null) {
    session!.dispatch({ ResourceLoaded: [snapshot.resource_request, { Err: "NoFiles" }] });
  }
  drawProblems();
}

/** Whether the selected Node has a row: not when the Filter found nothing. */
const isSeen = () => snapshot?.selection != null && snapshot.selection.row !== null;
const several = () => snapshot?.selection?.several ?? null;
/** Of one Node; several have none. */
const parts = () => isSeen() && !several() ? partsOf(snapshot!.selection!.detail) : [];

function showDetail(): void {
  const { scrollTop } = detail;
  const count = parts().length;
  chosen = Math.max(0, Math.min(chosen, count - 1));
  if (field && !field.part) detail.replaceChildren(field.box.element);
  else {
    const at = field?.part ? { part: field.part, element: field.box.element } : null;
    detail.replaceChildren(
      ...(count ? drawDetail(snapshot!.selection!.detail, chosen, at, session!.hasFixedNames()) : []),
    );
    if (several()) {
      detail.append(el("div", { class: "px-1 py-0.5 text-label text-muted" }, STRINGS.selected(several()!.count)));
    }
  }
  detail.scrollTop = scrollTop;
  if (count && !field) detail.setAttribute("aria-activedescendant", `part-${chosen}`);
  else detail.removeAttribute("aria-activedescendant");
}

/** The core names what is no Element in English. */
function pathOf({ breadcrumb, detail: { body } }: Selection): Crumb[] {
  if ("Element" in body) return breadcrumb;
  const label = "Text" in body ? STRINGS.text : "Comment" in body ? STRINGS.comment : STRINGS.declaration;
  return [...breadcrumb.slice(0, -1), { ...breadcrumb.at(-1)!, label }];
}

function drawBreadcrumb(crumbs: Crumb[]): HTMLElement[] {
  const shown: (Crumb | null)[] = crumbs.length > CRUMBS + 1 ? [crumbs[0], null, ...crumbs.slice(1 - CRUMBS)] : crumbs;
  return shown.flatMap((crumb, index) => {
    const last = index === shown.length - 1;
    const part = crumb
      ? el("button", {
        type: "button",
        "data-crumb": crumb.id,
        class: `min-w-4 truncate rounded-control -outline-offset-2 outline-accent focus-visible:outline-2 ${
          last ? "font-semibold text-accent" : "text-muted hover:text-text"
        }`,
      }, crumb.label)
      : el("span", { class: "shrink-0 text-dim" }, "…");
    return index === 0 ? [part] : [el("span", { class: "shrink-0 text-dim" }, "›"), part];
  });
}

/** Shows the view the core is in now. `sameText`: the text shown is the core's already. */
function show(sameText = false): void {
  const now = session!.snapshot(0, 0);
  const next = now.repair ? "repair" : now.raw ? "text" : "tree";
  if (next !== "text" || view !== "text") {
    raw?.destroy();
    raw = null;
  }
  const other = next !== view;
  view = next;
  panes.hidden = view !== "tree";
  rawPane.hidden = view !== "text";
  repair.element.hidden = view !== "repair";
  if (raw && sameText) raw.applied();
  else if (raw) raw.sync();
  else if (view === "text") {
    raw = new Raw(session!, rawText, {
      changed: refresh,
      undo: (again) => send(again ? "Redo" : "Undo"),
      differed: () => {
        refresh();
        tell(STRINGS.differed, true);
      },
      failed: stopped,
    });
  }
  refresh(other);
  if (view === "repair") repair.show(file!.name);
  else if (other) focusView();
}

function focusView(): void {
  if (view === "repair") repair.focus();
  else if (raw) raw.focus();
  else tree.element.focus();
}

/** Empty, but for the reason of an error on the caret's line. */
function clearStatus(): void {
  const reason = raw?.reason;
  if (reason) tell(reason, true);
  else status.replaceChildren();
  showsReason = !!reason;
}

/** Why something was refused, or what was done; until the next key or press. */
function tell(message: string, refused = false): void {
  showsReason = false;
  status.replaceChildren(
    ...(refused ? [el("span", { class: "shrink-0 text-caption leading-none text-error" }, "✖")] : []),
    el("span", { class: `truncate ${refused ? "text-text" : ""}` }, message),
  );
}

// --- What can be done

function send(intent: Intent, follow = false): boolean {
  const refusal = session!.dispatch(intent);
  if (view === "text") raw!.sync();
  refresh(follow);
  if (refusal) tell(refusal.message, true);
  return refusal === null;
}

/** Says so when done, as the tree shows no white space. */
function format(intent: Intent = "FormatDocument"): void {
  const refusal = session!.dispatch(intent);
  refresh();
  if (!refusal) tell(STRINGS.formatted);
  else tell(refusal.message, refusal.message !== STRINGS.nothingToFormat);
}

/** Shows the list and goes to it. */
function openProblems(): void {
  if (snapshot!.problems.check_due) check();
  if (snapshot!.problems.total === 0) {
    tell(STRINGS.noProblems);
    return;
  }
  listOpen = true;
  drawProblems();
  problems.list.focus();
  chooseProblem((at) => at);
}

function closeProblems(): void {
  listOpen = false;
  drawProblems();
}

/** The tree goes along. */
function chooseProblem(to: (at: number, last: number, page: number) => number): void {
  // An entry could be of a Node that is gone.
  if (snapshot!.problems.check_due) check();
  const last = snapshot!.problems.total - 1;
  if (last < 0) return;
  problems.chosen = Math.max(0, Math.min(last, to(problems.chosen, last, problems.page)));
  const { clientHeight } = tree.element;
  send({ SelectProblem: problems.chosen }, true);
  // A long message takes a row from the tree.
  if (tree.element.clientHeight !== clientHeight) snapshot = tree.refresh(true);
}

/** What a Lint fix does. Then the next one is chosen. */
function fixProblem(index: number): void {
  const node = () => session!.problems(index, index + 1)[0]?.node;
  const meant = node();
  // The list was of the text before the last change.
  if (snapshot!.problems.check_due) check();
  if (node() !== meant) return;
  // Drawn once, at the end.
  problems.chosen = index;
  session!.dispatch({ SelectProblem: index });
  const refusal = session!.dispatch({ FixProblem: index });
  if (refusal) {
    refresh(true);
    tell(refusal.message, true);
    return;
  }
  check();
  if (snapshot!.problems.total === 0) refresh();
  else chooseProblem((at) => at);
}

const select = (id: NodeId) => send({ SelectNode: id }, true);

function selectRow(row: number): void {
  const at = tree.row(row);
  if (at) select(at.id);
}

function editSearch(): void {
  if (!settle()) return;
  searchInput.focus();
  searchInput.select();
}

/** Ends the search and the Filter. */
function endSearch(): void {
  if (snapshot?.search?.filter) session!.dispatch("ToggleFilter");
  searchInput.value = "";
  send({ Search: "" });
  tree.element.focus();
}

function step(intent: "NextMatch" | "PreviousMatch"): void {
  if (snapshot?.search) send(intent, true);
  else tell(STRINGS.notSearched);
}

function toggleFilter(): void {
  const first = snapshot?.search === null;
  send("ToggleFilter");
  if (first) editSearch();
}

// --- Editing

/** `part` null: the field takes the whole panel. */
function openField(
  target: Target,
  part: Part | null,
  content: string,
  { id = snapshot!.selection!.id, isNew = false, attributeNext = false } = {},
): void {
  const all = several();
  const isElement = "Element" in snapshot!.selection!.detail.body && !all;
  const label = all ? STRINGS.selected(all.count) : pathOf(snapshot!.selection!).at(-1)!.label;
  const box = new Field({
    target,
    id,
    content,
    value: typeof target === "object" && "Name" in target ? valueOf(target.Name) : "",
    isNew,
    crlf: session!.usesCrlf(),
    node: part ? undefined : { name: isElement ? `<${label}>` : label, isElement },
    submit,
    cancel: closeField,
  });
  const from = field?.from ?? (document.activeElement === detail ? detail : tree.element);
  field = { box, part, from, attributeNext };
  drawWidth();
  showDetail();
  box.focusAtEnd();
}

function closeField(): void {
  if (!field) return;
  const { box, from } = field;
  // A press elsewhere has already moved the focus.
  const focused = box.element.contains(document.activeElement) || document.activeElement === document.body;
  field = null;
  drawWidth();
  refresh();
  if (focused) (detail.offsetWidth ? from : tree.element).focus();
}

/** Gives what is typed to the core. False when it is refused: then the field stays. */
function submit(): boolean {
  const { box, attributeNext } = field!;
  const { target, text } = box;
  if (target === "NewName") {
    const refusal = session!.checkNewAttribute(box.id, text);
    if (refusal) box.refuse(refusal.message);
    else openField({ Value: text }, "add", "", { isNew: true });
    return refusal === null;
  }
  // What was copied is worth inserting as it is.
  const nothing = box.isInsert ? text.trim() === "" : target !== "Wrap" && !box.changed && !box.isNew;
  if (!nothing) {
    const refusal = session!.dispatch(box.intent);
    if (refusal) {
      box.refuse(refusal.message);
      return false;
    }
  }
  closeField();
  if (box.isNew && typeof target === "object" && "Value" in target) {
    chosen = parts().indexOf(`=${target.Value}`);
    showDetail();
  }
  if (attributeNext) openField("NewName", "add", "");
  return true;
}

/** Before anything else is done: what is typed is kept. False when it is refused. */
function settle(): boolean {
  while (field) {
    if (!field.box.changed && !field.box.isNew) closeField();
    else if (!submit()) {
      field.box.focus();
      return false;
    }
  }
  return true;
}

function valueOf(name: string): string {
  const { body } = snapshot!.selection!.detail;
  return "Element" in body ? body.Element.attributes.find(([each]) => each === name)![1] : "";
}

function rename(name: string): void {
  openField({ Name: name }, `=${name}`, name);
}

function editPart(part: Part): void {
  const { body, trailing_comment } = snapshot!.selection!.detail;
  if (part === "comment") openField("Comment", part, trailing_comment!.content, { id: trailing_comment!.id });
  else if (part === "add") openField("NewName", part, "");
  else if ("Text" in body) openField("Text", part, body.Text.content);
  else if ("Comment" in body) openField("Comment", part, body.Comment.content);
  else if ("Declaration" in body) openField("Declaration", part, body.Declaration.body);
  else if (part === "content") openField("Tag", part, body.Element.tag);
  else openField({ Value: part.slice(1) }, part, valueOf(part.slice(1)));
}

/** After the selected Node; inside the root Element, which can have no Element beside it. */
function insert(markup: string): void {
  const { breadcrumb, detail: { body } } = snapshot!.selection!;
  const inside = breadcrumb.length === 1 && "Element" in body && !several() && session!.hasRoot();
  openField({ Insert: inside ? "Inside" : "After" }, null, markup);
}

/** The Node's text, kept for `v`. `cut`: the Node goes. */
function take(id: NodeId, cut: boolean): string | null {
  const text = cut ? session!.cut(id) : session!.copy(id);
  if (typeof text !== "string") {
    tell(text.message, true);
    return null;
  }
  copied = text;
  if (cut) refresh();
  tell(cut ? STRINGS.wasCut : STRINGS.copied);
  return text;
}

async function toClipboard(id: NodeId, cut: boolean): Promise<void> {
  const text = take(id, cut);
  if (text === null) return;
  try {
    // Over http there is no `clipboard`; the `copy` event below then gives the text.
    if (navigator.clipboard) await navigator.clipboard.writeText(text);
    else {
      giving = text;
      if (!document.execCommand("copy")) tell(STRINGS.copiedHere);
    }
  } catch {
    tell(STRINGS.copiedHere);
  } finally {
    giving = null;
  }
}

/** For the keys and the menu: what each key does with the selected Node. */
const NODE: Record<string, (id: NodeId) => void> = {
  e: () => editPart("content"),
  a: () => insert(""),
  t: () => openField("Wrap", null, ""),
  T: (id) => send({ Unwrap: id }),
  r: (id) => send(isComment() ? { Unremark: id } : { Remark: [id] }),
  "=": (id) => format({ Format: id }),
  K: (id) => send({ Move: [id, "Up"] }),
  J: (id) => send({ Move: [id, "Down"] }),
  X: (id) => toClipboard(id, true),
  c: (id) => toClipboard(id, false),
  v: () => copied === null ? tell(STRINGS.nothingCopied) : insert(copied),
  d: (id) => send({ DeleteNode: id }),
};
const isComment = () => !several() && "Comment" in snapshot!.selection!.detail.body;
/** Those of `NODE` that several Nodes cannot do together. */
const FOR_ONE = "eaTKJ";

function onNode(key: string): boolean {
  if (!Object.hasOwn(NODE, key) || !isSeen()) return false;
  if (several() && FOR_ONE.includes(key)) tell(STRINGS.oneNodeOnly, true);
  else NODE[key](snapshot!.selection!.id);
  return true;
}

function onPart(key: string): boolean {
  const part = parts()[chosen];
  if (!part) return false;
  const { id, detail: { body, trailing_comment } } = snapshot!.selection!;
  if (key === "e") editPart(part);
  else if (key === "a" && "Element" in body) editPart("add");
  // A text has no Attributes: it gets a tag first.
  else if (key === "a" && "Text" in body) openField("Wrap", null, session!.wrapTag(), { attributeNext: true });
  else if (key === "n" && part.startsWith("=")) rename(part.slice(1));
  else if (key === "d" && part.startsWith("=")) send({ RemoveAttribute: [id, part.slice(1)] });
  else if (key === "d" && part === "comment") send({ DeleteNode: trailing_comment!.id });
  else return false;
  return true;
}

function choosePart(to: (at: number, last: number) => number): boolean {
  const last = parts().length - 1;
  // A long text scrolls instead.
  if (last < 1) return false;
  chosen = Math.max(0, Math.min(last, to(chosen, last)));
  showDetail();
  detail.children[chosen].scrollIntoView({ block: "nearest" });
  return true;
}

type Point = { x: number; y: number };

function nodeMenu(at: Point): void {
  const { menu } = STRINGS;
  const item = (key: string, label: string, off?: string | null): Item => ({
    key,
    label,
    off: off ?? (several() && FOR_ONE.includes(key) ? STRINGS.oneNodeOnly : null),
    act: () => onNode(key),
  });
  showMenu(
    `node ${snapshot!.selection!.id}`,
    [
      [
        item("a", menu.insert),
        item("t", menu.wrap),
        item("T", menu.unwrap),
        item("r", isComment() ? menu.unremark : menu.remark),
        item("=", STRINGS.format),
      ],
      [item("K", menu.up), item("J", menu.down)],
      [
        item("X", menu.cut),
        item("c", menu.copy),
        item("v", menu.paste, copied === null ? STRINGS.nothingCopied : null),
      ],
      [item("d", menu.delete)],
    ],
    at,
    tell,
  );
}

/** For an Attribute or the Trailing comment; the other parts have nothing but a click. */
function partMenu(part: Part, at: Point): void {
  const { menu } = STRINGS;
  const item = (key: string, label: string): Item => ({ key, label, act: () => onPart(key) });
  const edit = { ...item("e", part === "comment" ? menu.edit : menu.editValue), key: "enter" };
  const rename = part === "comment" ? [] : [item("n", menu.rename)];
  showMenu(`part ${part}`, [[edit, ...rename, item("d", menu.delete)]], at, tell);
}

/** Below a `⋮`. Asked for before anything is drawn again. */
function below(mark: Element): Point {
  const box = mark.getBoundingClientRect();
  return { x: box.left, y: box.bottom };
}

// --- The text, and its Repair

function showText(): void {
  session!.dispatch("ShowRaw");
  show();
}

/** Makes the text the document. Waits when changes are proposed for it. False when it is not done. */
async function apply(): Promise<boolean> {
  if (!raw!.check()) {
    refresh();
    tell(STRINGS.differed, true);
    return false;
  }
  const refusal = session!.dispatch("Apply");
  show(true);
  if (refusal) tell(refusal.message, true);
  else if (view !== "repair") tell(STRINGS.applied);
  if (refusal || view !== "repair") return refusal === null;
  return await new Promise((resolve) => answered = resolve);
}

function answer(accepted: boolean): void {
  const refusal = session!.dispatch(accepted ? "AcceptRepair" : "DeclineRepair");
  if (!refusal && accepted) selectFirst();
  show();
  if (refusal) tell(refusal.message, true);
  else if (accepted) tell(STRINGS.accepted);
  const tellIt = answered;
  answered = null;
  tellIt?.(accepted && !refusal);
}

function selectFirst(): void {
  const { selection, rows } = session!.snapshot(0, 1);
  if (!selection && rows[0]) session!.dispatch({ SelectNode: rows[0].id });
}

const leaveText = () =>
  alone(async () => {
    if (snapshot!.raw!.changed) {
      const answer = await ask(STRINGS.applyChanges, STRINGS.shownAfter, [
        STRINGS.keepTyping,
        STRINGS.drop,
        STRINGS.apply,
      ]);
      if (answer === 0 || (answer === 2 && !await apply())) return;
      if (answer === 1) session!.dispatch("Cancel");
    }
    const refusal = session!.dispatch("ShowTree");
    show();
    if (refusal) tell(refusal.message, true);
  });

/** The keys of a Repair. The browser itself scrolls with the arrows. */
function onRepairKey(event: KeyboardEvent): boolean {
  const key = event.key.toLowerCase();
  if (event.metaKey || event.ctrlKey) {
    if (key === "o" && !answered) openPicked();
    else if (key === "s" || key === "o") tell(STRINGS.answerFirst, true);
    else return false;
  } else if (event.altKey) return false;
  else if (event.key === "a") answer(true);
  else if (event.key === "d" || event.key === "Escape") answer(false);
  else if (event.key === "?") openKeys();
  else return repair.scroll(event.key);
  return true;
}

/** One at a time: a second file dropped while a question is open does nothing. */
async function alone(task: () => Promise<unknown>): Promise<void> {
  if (answered) {
    tell(STRINGS.answerFirst, true);
    return;
  }
  if (busy || hasStopped) return;
  busy = true;
  try {
    await task();
  } finally {
    busy = false;
  }
}

const openPicked = () => settle() && alone(async () => load(await pick()));

const openExample = () =>
  alone(() => {
    const bytes = new TextEncoder().encode(EXAMPLE);
    return load({ name: "example.xml", size: bytes.length, read: () => Promise.resolve(bytes), onDisk: false });
  });

async function load(picked: PickedFile | null): Promise<void> {
  if (!picked) return;
  if (snapshot?.unsaved) {
    const answer = await ask(STRINGS.saveChanges, STRINGS.hasChanges(file!.name), [
      STRINGS.stay,
      STRINGS.discard,
      STRINGS.save,
    ]);
    if (answer === 0 || (answer === 2 && !await write(false))) return;
  }
  if (picked.size > LARGE) {
    const text = STRINGS.isLarge(picked.name, picked.size);
    if (await ask(STRINGS.largeFile, text, [STRINGS.cancel, STRINGS.openAnyway]) === 0) return;
  }
  tell(STRINGS.opening(picked.name));
  // Opening keeps the page busy: the message has to be drawn before.
  await new Promise((resolve) => setTimeout(resolve, 30));
  await ready;
  let next: Session;
  let nextFile: OpenFile;
  try {
    const [read, bytes] = await OpenFile.read(picked);
    nextFile = read;
    next = open(bytes, picked.name, language);
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) throw error;
    const reason = typeof error === "string" ? STRINGS[error as LoadError] : (error as Error).message;
    tell(STRINGS.notOpened(picked.name, reason), true);
    return;
  }
  raw?.destroy();
  raw = null;
  session?.free();
  session = next;
  file = nextFile;
  toldOfDownload = false;
  selectFirst();
  tree.reset();
  listOpen = false;
  problems.chosen = 0;
  startPage.replaceWith(header, breadcrumb, panes, problems.element, rawPane, repair.element);
  show();
  // Then the bottom row has the reason.
  if (!showsReason) tell(STRINGS.opened(file.name));
  focusView();
}

const save = () => settle() && alone(() => write(false));

/** Whether it was saved. */
async function write(overwrite: boolean): Promise<boolean> {
  // What is typed in the text is applied first.
  if (snapshot?.raw && (snapshot.raw.changed || !snapshot.raw.has_tree) && !await apply()) return false;
  const bytes = session!.bytes();
  const saved = await file!.save(bytes, overwrite);
  switch (saved) {
    case "changed": {
      const text = STRINGS.changedOutside(file!.name);
      const answer = await ask(STRINGS.overwriteFile, text, [STRINGS.cancel, STRINGS.overwrite]);
      return answer === 1 && await write(true);
    }
    case "cancelled":
      return false;
    case "written":
      break;
    case "downloaded":
      if (file!.picked.onDisk && !toldOfDownload) {
        toldOfDownload = true;
        await ask(STRINGS.savedAsDownload, isSecureContext ? STRINGS.cannotWrite : STRINGS.cannotWriteHere, [
          STRINGS.ok,
        ]);
      }
      break;
    default: {
      const text = saved === "not allowed" ? STRINGS.saveNotAllowed : `${saved.failed}`;
      if (await ask(STRINGS.notSaved, text, [STRINGS.cancel, STRINGS.saveCopy]) === 1) {
        // The file itself still has the old text, so the changes stay unsaved.
        download(file!.name, bytes);
        tell(STRINGS.downloaded);
      }
      return false;
    }
  }
  session!.markSaved();
  refresh();
  tell(saved === "written" ? STRINGS.saved : STRINGS.downloaded);
  return true;
}

/** The core or the page failed: nothing can go on from here. */
async function stopped(error: unknown): Promise<void> {
  if (hasStopped) return;
  hasStopped = true;
  const reason = error instanceof Error ? error.message : String(error);
  let kept: Uint8Array | null = null;
  try {
    if (snapshot?.unsaved) {
      kept = snapshot.raw?.changed ? new TextEncoder().encode(session!.rawText()) : session!.bytes();
    }
  } catch {
    // The core is what failed.
  }
  const lost = snapshot?.unsaved && !kept;
  const text = kept ? STRINGS.changesKept(reason) : lost ? STRINGS.changesLost(reason) : STRINGS.stoppedBy(reason);
  const buttons = kept ? [STRINGS.saveCopy, STRINGS.reload] : [STRINGS.reload];
  while (await ask(STRINGS.stopped, text, buttons, { unasked: true }) < buttons.length - 1) {
    download(file!.name, kept!);
  }
  location.reload();
}

// --- The language

const openKeys = () => settle() && showKeys(changeLanguage);

/** At once, and without a change to the document, the text or the place in them. */
function changeLanguage(next: Language): void {
  setLanguage(next);
  rewrite();
  session?.setLanguage(next);
  raw?.rewrite();
  refresh();
  if (session && view === "repair") repair.write(file!.name);
  clearStatus();
}

// --- The border of the Detail panel

const WIDTH = "tagy.detail";
let width = readWidth();
let widthBefore = width || DETAIL;

function readWidth(): number {
  try {
    const kept = localStorage.getItem(WIDTH);
    const width = kept === null ? NaN : Number(kept);
    return Number.isFinite(width) ? width : DETAIL;
  } catch {
    return DETAIL;
  }
}

/** 0 hides it, and only its border stays. */
function setWidth(wanted: number): void {
  const most = Math.max(LEAST_DETAIL, panes.clientWidth - LEAST_TREE);
  width = wanted < LEAST_DETAIL / 2 ? 0 : Math.min(most, Math.max(LEAST_DETAIL, Math.round(wanted)));
  try {
    localStorage.setItem(WIDTH, String(width));
  } catch {
    // Not remembered, then.
  }
  drawWidth();
}

function drawWidth(): void {
  // What is being typed is always seen.
  const shown = width || (field ? widthBefore : 0);
  const hidden = shown === 0;
  const narrow = matchMedia("(max-width: 639px)").matches;
  if (hidden && side.contains(document.activeElement)) tree.element.focus();
  detailPanel.hidden = hidden;
  const listed = listOpen && view === "tree" && !(narrow && field);
  if (!listed && problems.element.contains(document.activeElement)) tree.element.focus();
  problems.show(listed);
  // On a phone the list takes its place.
  side.hidden = narrow && (hidden || listed);
  if (side.hidden && side.contains(document.activeElement)) tree.element.focus();
  side.style.width = narrow ? "" : hidden ? "6px" : `min(${shown}px, max(50%, 100% - ${LEAST_TREE}px))`;
  border.setAttribute("aria-valuenow", String(width));
}

function toggleDetail(): void {
  if (width) widthBefore = width;
  setWidth(width ? 0 : widthBefore);
}

border.addEventListener("pointerdown", (event) => {
  if (event.button !== 0) return;
  border.setPointerCapture(event.pointerId);
});
border.addEventListener("pointermove", (event) => {
  if (border.hasPointerCapture(event.pointerId)) setWidth(panes.getBoundingClientRect().right - event.clientX);
});
border.addEventListener("dblclick", () => setWidth(DETAIL));
border.addEventListener("keydown", (event) => {
  if (event.key === "ArrowLeft") setWidth(width ? width + 20 : LEAST_DETAIL);
  else if (event.key === "ArrowRight") setWidth(width > LEAST_DETAIL ? width - 20 : 0);
  else return;
  event.preventDefault();
});
matchMedia("(max-width: 639px)").addEventListener("change", drawWidth);

// --- Mouse and keyboard

/** A press leaves the focus where it is: the keys go on in the tree. */
function onPress(element: HTMLElement, action: () => void): void {
  element.addEventListener("mousedown", (event) => event.preventDefault());
  element.addEventListener("click", () => {
    if (element.getAttribute("aria-disabled") !== "true") action();
    else tell(element.title);
  });
}
onPress(openButton, openPicked);
onPress(startButton, openPicked);
onPress(exampleButton, openExample);
onPress(saveButton, save);
onPress(undoButton, () => send("Undo"));
onPress(redoButton, () => send("Redo"));
onPress(keysButton, openKeys);
onPress(previousButton, () => step("PreviousMatch"));
onPress(nextButton, () => step("NextMatch"));
onPress(treeButton, () => view === "text" && leaveText());
onPress(textButton, () => view === "tree" && showText());
onPress(whitespaceChip, () => send("ToggleWhitespace"));
onPress(cancelButton, () => send("Cancel"));
onPress(applyButton, () => alone(apply));
onPress(repair.accept, () => answer(true));
onPress(repair.decline, () => answer(false));
onPress(formatButton, () => format());
onPress(expandButton, () => send("ExpandAll"));
onPress(collapseButton, () => send("CollapseAll"));
onPress(problemsButton, () => listOpen ? closeProblems() : openProblems());
onPress(problems.close, closeProblems);
onPress(filterChip, toggleFilter);
onPress(commentsChip, () => send("ToggleComments"));

breadcrumb.addEventListener("click", (event) => {
  const crumb = (event.target as Element).closest<HTMLElement>("[data-crumb]");
  if (!crumb) return;
  select(Number(crumb.dataset.crumb));
  focusView();
});

// First of all, a press elsewhere keeps what is typed. When that is refused, it does nothing more.
addEventListener("click", (event) => {
  const target = event.target as Node;
  if (!field || field.box.element.contains(target) || border.contains(target) || settle()) return;
  event.preventDefault();
  event.stopImmediatePropagation();
}, true);

/** Then its menu is for all of them. */
const isAmongSeveral = (row: Element) => several() !== null && row.getAttribute("aria-selected") === "true";

const drag = new Drag(tree, {
  session: () => session!,
  begin(id) {
    const row = tree.element.querySelector(`[data-id="${id}"]`);
    if (busy || !row || !settle()) return null;
    if (!isAmongSeveral(row)) session!.dispatch({ SelectNode: id });
    const { selection } = session!.snapshot(0, 0);
    const all = selection!.several;
    const at = (row: number) => session!.snapshot(row, row + 1).rows[0];
    return {
      moved: selection!.id,
      several: all && [at(all.rows.start).id, at(all.rows.end - 1).id],
      label: all ? STRINGS.nodes(all.count) : label(at(selection!.row!)),
    };
  },
  restore({ moved, several }) {
    if (!several) return moved;
    session!.dispatch({ SelectNode: several[0] });
    session!.dispatch({ SelectTo: several[1] });
    return session!.snapshot(0, 0).selection!.id;
  },
  refresh,
  isInside: (id) => session!.snapshot(0, 0).selection!.breadcrumb.some((crumb) => crumb.id === id),
  tell: (reason) => reason === null ? clearStatus() : tell(reason, true),
});

let lastClick = { id: -1, time: 0 };
tree.element.addEventListener("click", (event) => {
  const target = event.target as Element;
  const row = target.closest<HTMLElement>("[data-id]");
  if (!row) return;
  const id = Number(row.dataset.id);
  const mark = target.closest("[data-menu]");
  if (mark) {
    const at = below(mark);
    if (isAmongSeveral(row) || select(id)) nodeMenu(at);
    return;
  }
  if (event.shiftKey && isSeen()) {
    send({ SelectTo: id });
    return;
  }
  const canFold = row.hasAttribute("aria-expanded");
  if (canFold && target.closest("[data-fold]")) {
    send({ ToggleCollapse: id });
    return;
  }
  // The first click draws the rows again, so the browser's `dblclick` may not come.
  const double = lastClick.id === id && event.timeStamp - lastClick.time < 400;
  lastClick = { id: double ? -1 : id, time: event.timeStamp };
  if (double && canFold) send({ ToggleCollapse: id });
  else if (!double) select(id);
});

tree.element.addEventListener("contextmenu", (event) => {
  event.preventDefault();
  if (busy || !settle()) return;
  const row = (event.target as Element).closest<HTMLElement>("[data-id]");
  if (row) {
    if (isAmongSeveral(row) || select(Number(row.dataset.id))) nodeMenu({ x: event.clientX, y: event.clientY });
  } else if (event.button !== 2 && isSeen()) {
    // By the keyboard: at the selected row.
    const mark = tree.element.querySelector("[data-current] [data-menu]");
    if (mark) nodeMenu(below(mark));
  }
});

detail.addEventListener("click", (event) => {
  const target = event.target as Element;
  const index = partAt(target);
  // Text that was just marked, to be copied.
  if (index === -1 || !getSelection()?.isCollapsed) return;
  const mark = target.closest("[data-menu]");
  const at = mark && below(mark);
  chosen = index;
  showDetail();
  if (at) partMenu(parts()[index], at);
  else if (target.closest("[data-value]")) editPart(parts()[index]);
  else if (target.closest("[data-name]")) rename(parts()[index].slice(1));
});
detail.addEventListener("contextmenu", (event) => {
  const target = event.target as Element;
  // The browser's own menu has Copy and Paste.
  if (busy || field?.box.element.contains(target) || !getSelection()?.isCollapsed) return;
  event.preventDefault();
  if (!settle()) return;
  const index = target === detail ? chosen : partAt(target);
  const part = parts()[index];
  if (!part?.startsWith("=") && part !== "comment") return;
  chosen = index;
  const at = target === detail ? below(detail.children[index]) : { x: event.clientX, y: event.clientY };
  showDetail();
  partMenu(part, at);
});

/** Its number now: the element may be from before the last change. */
function partAt(target: Element): number {
  const part = target.closest<HTMLElement>("[data-part]")?.dataset.part;
  return part === undefined ? -1 : parts().indexOf(part as Part);
}

/** The keys go to the tree, and no text is marked elsewhere. */
function isOnTree(event: ClipboardEvent): boolean {
  const { activeElement } = document;
  return !event.defaultPrevented && !busy && view === "tree" && isSeen() &&
    (activeElement === tree.element || activeElement === document.body) && (getSelection()?.isCollapsed ?? true);
}
for (const type of ["copy", "cut"] as const) {
  addEventListener(type, (event) => {
    if (giving === null && !isOnTree(event)) return;
    const text = giving ?? take(snapshot!.selection!.id, type === "cut");
    if (text === null) return;
    event.clipboardData!.setData("text/plain", text);
    event.preventDefault();
  });
}
addEventListener("paste", (event) => {
  if (!isOnTree(event)) return;
  const text = event.clipboardData!.getData("text/plain");
  if (text.trim() === "") return;
  event.preventDefault();
  insert(text);
});

function search(): void {
  if (searchInput.value !== (snapshot?.search?.text ?? "")) send({ Search: searchInput.value });
}
searchInput.addEventListener("input", (event) => {
  if (!(event as InputEvent).isComposing) search();
});
searchInput.addEventListener("compositionend", search);
searchInput.addEventListener("keydown", (event) => {
  if (event.isComposing || event.keyCode === 229) return;
  if (event.key === "Escape" || (event.key === "Enter" && searchInput.value === "")) {
    endSearch();
  } else if (event.key === "Enter") {
    // Nothing found: the text can be changed at once.
    if (!snapshot?.search?.total) return;
    if (snapshot.search.current === null) step("NextMatch");
    tree.element.focus();
  } else {
    return;
  }
  event.preventDefault();
});

problems.list.addEventListener("click", (event) => {
  const entry = (event.target as Element).closest<HTMLElement>("[data-problem]");
  if (!entry) return;
  const index = Number(entry.dataset.problem);
  if ((event.target as Element).closest("[data-fix]")) fixProblem(index);
  else chooseProblem(() => index);
});

addEventListener("pointerdown", clearStatus, true);
// Not in the middle of a press: the row under it would be another one when it ends.
addEventListener("pointerdown", () => clearTimeout(rest), true);
for (const type of ["pointerup", "pointercancel", "keydown"]) addEventListener(type, restart, true);
addEventListener("keydown", (event) => {
  if (hasStopped || event.defaultPrevented) return;
  if (!["Shift", "Control", "Alt", "Meta"].includes(event.key) && (!busy || answered)) clearStatus();
  if (view === "repair" && session) {
    if (onRepairKey(event)) event.preventDefault();
    return;
  }
  const actions = {
    open: openPicked,
    save,
    send,
    format: () => format(),
    select,
    selectRow,
    editSearch,
    endSearch,
    toggleFilter,
    step,
    toggleDetail,
    showText,
    leaveText,
    noSearchInText: () => tell(STRINGS.noSearchInText),
    focusTree: () => tree.element.focus(),
    node: onNode,
    part: onPart,
    choosePart,
    openProblems,
    closeProblems,
    chooseProblem,
    fixProblem: () => fixProblem(problems.chosen),
    showKeys: openKeys,
  };
  if (busy) {
    // The browser's own Save and Open are not wanted either.
    if ((event.metaKey || event.ctrlKey) && ["s", "o"].includes(event.key.toLowerCase())) event.preventDefault();
  } else if (onKey(event, actions, snapshot, () => tree.page)) {
    event.preventDefault();
  }
});

// Text that is cut off shows whole under the pointer.
addEventListener("mouseover", (event) => {
  const text = event.target;
  if (!(text instanceof HTMLElement) || !text.classList.contains("truncate")) return;
  if (text.scrollWidth > text.clientWidth) text.title = text.textContent!.slice(0, 2000);
  else text.removeAttribute("title");
});

const holdsFile = (event: DragEvent) => event.dataTransfer?.types.includes("Files") ?? false;
addEventListener("dragover", (event) => {
  if (!holdsFile(event)) return;
  event.preventDefault();
  dropPage.hidden = busy;
});
addEventListener("dragleave", (event) => {
  if (event.relatedTarget === null) dropPage.hidden = true;
});
addEventListener("drop", (event) => {
  dropPage.hidden = true;
  if (!holdsFile(event)) return;
  event.preventDefault();
  if (busy || !settle()) return;
  const picked = dropped(event.dataTransfer!);
  alone(async () => load(await picked));
});

addEventListener("beforeunload", (event) => {
  if ((snapshot?.unsaved || field?.box.changed) && !hasStopped) event.preventDefault();
});

// --- Start

addEventListener("error", (event) => {
  // Without an error it is only a notice, as of a ResizeObserver.
  if (event.error) stopped(event.error);
});
addEventListener("unhandledrejection", (event) => stopped(event.reason));

document.body.replaceChildren(startPage, bottomRow, dropPage);
drawWidth();
let height = 0;
const sizes = new ResizeObserver(() => {
  if (view === "repair" && session) repair.draw();
  wholeProblem.textContent = problems.cut;
  if (view !== "tree" || tree.element.clientHeight === height) return;
  height = tree.element.clientHeight;
  refresh();
});
sizes.observe(tree.element);
sizes.observe(document.body);
launched((picked) => alone(async () => load(await picked)));
// Some browsers refuse it, as in a private window: then the page only needs the network.
navigator.serviceWorker?.register("sw.js").catch(() => {});
await ready;
