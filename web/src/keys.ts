// Which key does what. Those of `tagy-tui`, with the browser's own where people expect them.

import type { Intent, NodeId, Snapshot } from "./types.ts";

/** What a key can do; `app.ts` does it. */
export interface Actions {
  open(): void;
  save(): void;
  send(intent: Intent): void;
  format(): void;
  select(id: NodeId): void;
  selectRow(row: number): void;
  editSearch(): void;
  endSearch(): void;
  toggleFilter(): void;
  step(intent: "NextMatch" | "PreviousMatch"): void;
  toggleDetail(): void;
  showText(): void;
  leaveText(): void;
  noSearchInText(): void;
  focusTree(): void;
  /** Does what the key means for the selected Node, or for the chosen part of the Detail panel. */
  node(key: string): boolean;
  part(key: string): boolean;
  /** Chooses in the Detail panel; false when there is only one part. */
  choosePart(to: (at: number, last: number) => number): boolean;
  openProblems(): void;
  closeProblems(): void;
  /** Chooses in the Problems list. */
  chooseProblem(to: (at: number, last: number, page: number) => number): void;
  fixProblem(): void;
  showKeys(): void;
}

const MAC = /Mac|iPhone|iPad/.test(navigator.platform);

/** Whether the key was one of tagy's. */
export function onKey(event: KeyboardEvent, on: Actions, snapshot: Snapshot | null, page: () => number): boolean {
  // Letters that an input method is still putting together.
  if (event.isComposing || event.keyCode === 229) return false;
  const target = event.target instanceof Element ? event.target : document.body;
  const typing = target.matches("input, textarea");
  if (snapshot?.raw) return onTextKey(event, on, snapshot, target);
  // On a Mac, Control moves the caret in a field.
  if (event.metaKey || (event.ctrlKey && !(MAC && typing))) {
    return !event.altKey && onShortcut(event, on, snapshot, typing);
  }
  if (event.altKey || event.ctrlKey || typing || !snapshot) return false;
  switch (event.key) {
    case "?":
      on.showKeys();
      return true;
    case "/":
      on.editSearch();
      return true;
  }
  if (target.matches("[data-problems]")) return onProblemKey(event, on);
  if (target.matches("[role=listbox]")) return onDetailKey(event.key, on);
  // Reached by Tab, a button has its own keys.
  if (target !== document.body && !target.matches("[role=tree]")) return false;
  if (event.shiftKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
    if (snapshot.selection?.row != null) on.send({ ExtendSelection: event.key === "ArrowUp" ? "Up" : "Down" });
    return true;
  }
  return onTreeKey(event.key, on, snapshot, page);
}

/** While the Raw pane is shown. What is typed in it is no key of tagy's. */
function onTextKey(event: KeyboardEvent, on: Actions, snapshot: Snapshot, target: Element): boolean {
  if (event.metaKey || (event.ctrlKey && !MAC) || (event.ctrlKey && "soyz".includes(event.key.toLowerCase()))) {
    if (event.altKey) return false;
    if (event.key.toLowerCase() !== "f") return onShortcut(event, on, snapshot, false);
    on.noSearchInText();
    return true;
  }
  if (event.altKey || event.ctrlKey) return false;
  if (event.key === "Escape") on.leaveText();
  else if (event.key === "?" && !target.closest("[contenteditable=true]")) on.showKeys();
  else return false;
  return true;
}

function onShortcut(event: KeyboardEvent, on: Actions, snapshot: Snapshot | null, typing: boolean): boolean {
  const key = event.key.toLowerCase();
  if (key === "o" && !event.shiftKey) {
    on.open();
    return true;
  }
  if (!snapshot) return false;
  if (key === "s" && !event.shiftKey) on.save();
  else if (key === "f" && !event.shiftKey) on.editSearch();
  // In a field, the field's own.
  else if (key === "z" && !typing) on.send(event.shiftKey ? "Redo" : "Undo");
  else if (key === "y" && !typing && !event.shiftKey) on.send("Redo");
  else return false;
  return true;
}

/** The same in the Document tree and the Detail panel. */
function onViewKey(key: string, on: Actions): boolean {
  switch (key) {
    case "i":
      on.toggleDetail();
      return true;
    case "p":
      on.openProblems();
      return true;
    case "x":
      on.showText();
      return true;
    case "w":
      on.save();
      return true;
    case "z":
      on.send("Undo");
      return true;
    case "y":
      on.send("Redo");
      return true;
    case "F":
      on.format();
      return true;
  }
  return false;
}

function onProblemKey({ key, shiftKey }: KeyboardEvent, on: Actions): boolean {
  switch (key) {
    case "Escape":
    case "p":
      on.closeProblems();
      return true;
    case "Tab":
      if (shiftKey) return false;
      on.focusTree();
      return true;
    case "Enter":
      on.focusTree();
      return true;
    case "m":
      on.fixProblem();
      return true;
    case "ArrowUp":
    case "k":
      on.chooseProblem((at) => at - 1);
      return true;
    case "ArrowDown":
    case "j":
      on.chooseProblem((at) => at + 1);
      return true;
    case "PageUp":
      on.chooseProblem((at, _, page) => at - Math.max(1, page - 1));
      return true;
    case "PageDown":
      on.chooseProblem((at, _, page) => at + Math.max(1, page - 1));
      return true;
    case "Home":
    case "g":
      on.chooseProblem(() => 0);
      return true;
    case "End":
    case "G":
      on.chooseProblem((_, last) => last);
      return true;
  }
  return onViewKey(key, on);
}

const SAME: Record<string, string> = { Enter: "e", Delete: "d" };

function onDetailKey(key: string, on: Actions): boolean {
  switch (key) {
    case "Escape":
      on.focusTree();
      return true;
    case "ArrowUp":
    case "k":
      return on.choosePart((at) => at - 1);
    case "ArrowDown":
    case "j":
      return on.choosePart((at) => at + 1);
    case "Home":
    case "g":
      return on.choosePart(() => 0);
    case "End":
    case "G":
      return on.choosePart((_, last) => last);
  }
  return onViewKey(key, on) || on.part(SAME[key] ?? key);
}

function onTreeKey(key: string, on: Actions, snapshot: Snapshot, page: () => number): boolean {
  if (onViewKey(key, on)) return true;
  const { selection, search, total_rows } = snapshot;
  const row = selection?.row ?? null;
  const shown = selection && row !== null
    ? { id: selection.id, row, fold: snapshot.rows.find(({ id }) => id === selection.id)?.fold ?? null }
    : null;
  switch (key) {
    case "n":
      on.step("NextMatch");
      return true;
    case "N":
      on.step("PreviousMatch");
      return true;
    case "f":
      on.toggleFilter();
      return true;
    case "C":
      on.send("ToggleComments");
      return true;
    case "9":
      on.send("ExpandAll");
      return true;
    case "0":
      on.send("CollapseAll");
      return true;
    case "1":
      if (shown) on.send({ ExpandLevel: shown.id });
      return true;
    case "2":
      if (shown) on.send({ CollapseLevel: shown.id });
      return true;
    case "Escape":
      if (search) on.endSearch();
      return search !== null;
  }
  const last = total_rows - 1;
  if (last < 0) return false;
  const at = row ?? 0;
  // One row of overlap between pages.
  const step = () => Math.max(1, page() - 1);
  const go = (row: number) => on.selectRow(Math.max(0, Math.min(last, row)));
  const parent = () => {
    const above = shown && selection!.breadcrumb.at(-2);
    if (above) on.select(above.id);
  };
  switch (key) {
    case "ArrowUp":
    case "k":
      go(at - 1);
      return true;
    case "ArrowDown":
    case "j":
      go(at + 1);
      return true;
    case "PageUp":
      go(at - step());
      return true;
    case "PageDown":
      go(at + step());
      return true;
    case "Home":
    case "g":
      go(0);
      return true;
    case "End":
    case "G":
      go(last);
      return true;
    case "Backspace":
      parent();
      return true;
    case "ArrowRight":
    case "l":
      if (shown?.fold === "Collapsed") on.send({ ToggleCollapse: shown.id });
      else if (shown?.fold === "Expanded") go(at + 1);
      return true;
    case "ArrowLeft":
    case "h":
      if (shown?.fold === "Expanded") on.send({ ToggleCollapse: shown.id });
      else parent();
      return true;
    case " ":
      if (shown?.fold) on.send({ ToggleCollapse: shown.id });
      return true;
  }
  return shown !== null && on.node(SAME[key] ?? key);
}
