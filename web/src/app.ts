// The page. It draws the Snapshot and sends Intents; what is allowed, the core decides.

import { open, type Session, start } from "./core.ts";
import { drawDetail } from "./detail.ts";
import { ask, showKeys } from "./dialog.ts";
import { button, chip, el, setOff, toolButton } from "./dom.ts";
import { download, dropped, OpenFile, pick, type PickedFile } from "./files.ts";
import { onKey } from "./keys.ts";
import { EXAMPLE, STRINGS } from "./strings.ts";
import { Tree } from "./tree.ts";
import type { Crumb, Intent, LoadError, NodeId, Snapshot } from "./types.ts";

/** A file above this many bytes is asked about first. */
const LARGE = 50_000_000;
/** The first Breadcrumb parts and the last ones are shown, for a deep Node. */
const CRUMBS = 6;
/** Pixels: the least of each side of the border, and the Detail panel at first. */
const LEAST_DETAIL = 160;
const LEAST_TREE = 240;
const DETAIL = 288;

let session: Session | null = null;
let file: OpenFile | null = null;
let snapshot: Snapshot | null = null;
/** Something is being opened, saved or asked: nothing else can start. */
let busy = false;
let toldOfDownload = false;
let hasStopped = false;
const ready = start();

// --- The window

const name = el("span", { class: "truncate pr-1 text-body font-semibold text-text" });
const unsavedMark = el("span", {
  class: "shrink-0 text-caption text-accent",
  role: "img",
  "aria-label": STRINGS.unsaved,
  title: STRINGS.unsaved,
}, "●");
const openButton = toolButton(STRINGS.open);
const saveButton = toolButton(STRINGS.save);
const undoButton = toolButton(STRINGS.undo);
const redoButton = toolButton(STRINGS.redo);
const keysButton = toolButton("?");
keysButton.setAttribute("aria-label", STRINGS.keys);
const header = el(
  "header",
  { class: "flex h-9 shrink-0 items-center gap-1 border-b border-border bg-surface px-2" },
  name,
  unsavedMark,
  el("span", { class: "w-2 shrink-0" }),
  openButton,
  saveButton,
  el("span", { class: "mx-1 h-4 w-px shrink-0 bg-border" }),
  undoButton,
  redoButton,
  el("span", { class: "flex-1" }),
  keysButton,
);

const breadcrumb = el("nav", {
  "aria-label": STRINGS.breadcrumb,
  class: "flex h-6 shrink-0 items-center gap-1 overflow-hidden border-b border-border bg-surface px-2 text-label",
});

const searchInput = el("input", {
  type: "text",
  placeholder: STRINGS.search,
  "aria-label": STRINGS.search,
  autocomplete: "off",
  autocapitalize: "off",
  spellcheck: "false",
  class:
    "min-w-0 flex-1 rounded-control border border-border bg-panel px-1.5 py-0.5 text-text outline-offset-1 outline-accent placeholder:text-dim focus-visible:outline-2",
});
const matchCount = el("span", { class: "shrink-0 text-micro text-muted" });
const previousButton = toolButton("▴");
const nextButton = toolButton("▾");
previousButton.setAttribute("aria-label", STRINGS.previousMatch);
nextButton.setAttribute("aria-label", STRINGS.nextMatch);
const filterChip = chip(STRINGS.filter);
filterChip.title = STRINGS.filterTitle;
const commentsChip = chip(STRINGS.hideComments);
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

const tree = new Tree((from, to) => session!.snapshot(from, to));
const detail = el("div", {
  tabindex: 0,
  "aria-label": STRINGS.detailPanel,
  role: "region",
  class: "min-h-0 flex-1 overflow-auto bg-panel p-1 -outline-offset-2 outline-accent focus-visible:outline-2",
});
const detailPanel = el("div", { class: "flex min-h-0 flex-1 flex-col" }, title(STRINGS.detailPanel), detail);
const border = el("div", {
  role: "separator",
  tabindex: 0,
  "aria-orientation": "vertical",
  "aria-label": STRINGS.detailBorder,
  title: STRINGS.detailBorder,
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
    title(STRINGS.documentTree),
    searchBar,
    tree.element,
  ),
  side,
);

const startButton = button(STRINGS.openFile, "primary");
const exampleButton = button(STRINGS.example, "secondary");
const PANEL = "flex flex-1 flex-col items-center justify-center gap-3 rounded-panel border border-dashed p-4";
const startPage = el(
  "main",
  { class: "flex min-h-0 flex-1 p-4" },
  el(
    "div",
    { class: `${PANEL} border-border` },
    el("span", { class: "text-center text-title font-semibold" }, STRINGS.dropHere),
    el("div", { class: "flex flex-wrap justify-center gap-2" }, exampleButton, startButton),
    el("span", { class: "text-center text-label text-muted" }, STRINGS.staysHere),
  ),
);
const dropPage = el(
  "div",
  { class: "pointer-events-none fixed inset-0 z-10 flex bg-panel p-4", hidden: true },
  el(
    "div",
    { class: `${PANEL} border-accent bg-selected text-title font-semibold text-accent` },
    STRINGS.dropToOpen,
  ),
);

const status = el("div", {
  role: "status",
  class: "flex h-7 shrink-0 items-center gap-2 border-t border-border bg-surface px-2 text-label text-muted",
});

function title(text: string): HTMLElement {
  return el("h2", {
    class:
      "shrink-0 truncate border-b border-border bg-surface px-2 py-1 text-micro font-semibold tracking-wide text-muted uppercase",
  }, text);
}

// --- Drawing

/** Takes a new Snapshot and draws all. `follow`: see `Tree.refresh`. */
function refresh(follow = false): void {
  if (!session || !file) return;
  const before = snapshot?.selection?.id;
  snapshot = tree.refresh(follow);
  const { selection, search, unsaved } = snapshot;

  name.textContent = file.name;
  document.title = `${unsaved ? "● " : ""}${file.name} — ${STRINGS.app}`;
  unsavedMark.hidden = !unsaved;
  setOff(saveButton, unsaved ? null : STRINGS.nothingToSave);
  setOff(undoButton, snapshot.can_undo ? null : STRINGS.nothingToUndo);
  setOff(redoButton, snapshot.can_redo ? null : STRINGS.nothingToRedo);

  breadcrumb.replaceChildren(...drawBreadcrumb(selection?.breadcrumb ?? []));

  // What is being typed is the newer one.
  if (document.activeElement !== searchInput) searchInput.value = search?.text ?? "";
  matchCount.textContent = `${search?.current == null ? 0 : search.current + 1}/${search?.total ?? 0}`;
  const noMatch = search?.total ? null : STRINGS.notSearched;
  setOff(previousButton, noMatch);
  setOff(nextButton, noMatch);
  filterChip.setAttribute("aria-pressed", String(search?.filter ?? false));
  commentsChip.setAttribute("aria-pressed", String(snapshot.comments_hidden));

  const scrolled = selection?.id === before ? detail.scrollTop : 0;
  detail.replaceChildren(...(selection && selection.row !== null ? drawDetail(selection.detail) : []));
  detail.scrollTop = scrolled;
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

/** Why something was refused, or what was done; until the next key or press. */
function tell(message: string, refused = false): void {
  status.replaceChildren(
    ...(refused ? [el("span", { class: "shrink-0 text-caption leading-none text-error" }, "✖")] : []),
    el("span", { class: `truncate ${refused ? "text-text" : ""}` }, message),
  );
}

// --- What can be done

function send(intent: Intent, follow = false): boolean {
  const refusal = session!.dispatch(intent);
  refresh(follow);
  if (refusal) tell(refusal.message, true);
  return refusal === null;
}

const select = (id: NodeId) => send({ SelectNode: id }, true);

function selectRow(row: number): void {
  const at = tree.row(row);
  if (at) select(at.id);
}

function editSearch(): void {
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

/** One at a time: a second file dropped while a question is open does nothing. */
async function alone(task: () => Promise<unknown>): Promise<void> {
  if (busy || hasStopped) return;
  busy = true;
  try {
    await task();
  } finally {
    busy = false;
  }
}

const openPicked = () => alone(async () => load(await pick()));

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
    next = open(bytes, picked.name);
  } catch (error) {
    if (error instanceof WebAssembly.RuntimeError) throw error;
    const reason = typeof error === "string" ? STRINGS[error as LoadError] : (error as Error).message;
    tell(STRINGS.notOpened(picked.name, reason), true);
    return;
  }
  const { raw, repair, rows, selection } = next.snapshot(0, 1);
  if (raw || repair) {
    const error = next.snapshot(0, 1);
    const first = error.repair?.rows.find((row) => "Error" in row);
    const [line, reason] = first && "Error" in first ? [first.Error.line, first.Error.message] : rawError(next);
    next.free();
    tell(STRINGS.notOpened(picked.name, STRINGS.notWellFormed(line, reason)), true);
    return;
  }
  session?.free();
  session = next;
  file = nextFile;
  toldOfDownload = false;
  if (!selection && rows[0]) session.dispatch({ SelectNode: rows[0].id });
  tree.reset();
  startPage.replaceWith(header, breadcrumb, panes);
  refresh();
  tell(STRINGS.opened(file.name));
  tree.element.focus();
}

function rawError(session: Session): [line: number, reason: string] {
  const lines = session.snapshot(0, session.snapshot(0, 0).raw!.total_lines).raw!.lines;
  const line = lines.findIndex((line) => line.error);
  return [line + 1, lines[line]?.error ?? ""];
}

const save = () => alone(() => write(false));

/** Whether it was saved. */
async function write(overwrite: boolean): Promise<boolean> {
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
    if (snapshot?.unsaved) kept = session!.bytes();
  } catch {
    // The core is what failed.
  }
  const lost = snapshot?.unsaved && !kept;
  const text = kept ? STRINGS.changesKept(reason) : lost ? STRINGS.changesLost(reason) : `${reason}.`;
  const buttons = kept ? [STRINGS.saveCopy, STRINGS.reload] : [STRINGS.reload];
  while (await ask(STRINGS.stopped, text, buttons, { unasked: true }) < buttons.length - 1) {
    download(file!.name, kept!);
  }
  location.reload();
}

// --- The border of the Detail panel

const WIDTH = "tagy.detail";
let width = readWidth();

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
  const hidden = width === 0;
  const narrow = matchMedia("(max-width: 639px)").matches;
  if (hidden && side.contains(document.activeElement)) tree.element.focus();
  detailPanel.hidden = hidden;
  side.hidden = hidden && narrow;
  side.style.width = narrow ? "" : hidden ? "6px" : `min(${width}px, max(50%, 100% - ${LEAST_TREE}px))`;
  border.setAttribute("aria-valuenow", String(width));
}

let widthBefore = width || DETAIL;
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
onPress(keysButton, showKeys);
onPress(previousButton, () => step("PreviousMatch"));
onPress(nextButton, () => step("NextMatch"));
onPress(filterChip, toggleFilter);
onPress(commentsChip, () => send("ToggleComments"));

breadcrumb.addEventListener("click", (event) => {
  const crumb = (event.target as Element).closest<HTMLElement>("[data-crumb]");
  if (!crumb) return;
  select(Number(crumb.dataset.crumb));
  tree.element.focus();
});

let lastClick = { id: -1, time: 0 };
tree.element.addEventListener("click", (event) => {
  const target = event.target as Element;
  const row = target.closest<HTMLElement>("[data-id]");
  if (!row) return;
  const id = Number(row.dataset.id);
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

addEventListener("pointerdown", () => status.replaceChildren(), true);
addEventListener("keydown", (event) => {
  if (hasStopped || event.defaultPrevented) return;
  if (!["Shift", "Control", "Alt", "Meta"].includes(event.key) && !busy) status.replaceChildren();
  const actions = {
    open: openPicked,
    save,
    send,
    select,
    selectRow,
    editSearch,
    endSearch,
    toggleFilter,
    step,
    toggleDetail,
    showKeys,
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
  const picked = dropped(event.dataTransfer!);
  alone(async () => load(await picked));
});

addEventListener("beforeunload", (event) => {
  if (snapshot?.unsaved && !hasStopped) event.preventDefault();
});

// --- Start

addEventListener("error", (event) => {
  // Without an error it is only a notice, as of a ResizeObserver.
  if (event.error) stopped(event.error);
});
addEventListener("unhandledrejection", (event) => stopped(event.reason));

document.body.replaceChildren(startPage, status, dropPage);
drawWidth();
let height = 0;
new ResizeObserver(() => {
  if (tree.element.clientHeight === height) return;
  height = tree.element.clientHeight;
  refresh();
}).observe(tree.element);
await ready;
