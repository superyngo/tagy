// The Raw pane: the whole text, in CodeMirror. Each change goes to the core at once, and the core
// keeps the undo steps. CodeMirror's own text is a second copy (ADR 0002): only this file has it,
// and each line that is drawn is compared with the core's.

import { Annotation, type ChangeSet, EditorSelection, EditorState, type Range, Text } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  type KeyBinding,
  keymap,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import { COLORS } from "./colors.ts";
import type { Session } from "./core.ts";
import { STRINGS } from "./strings.ts";
import type { ColorKind, Place, RawPane } from "./types.ts";

/** On a change that the core already has. */
const fromCore = Annotation.define<true>();

export interface RawActions {
  /** Something was typed, or the caret moved. */
  changed(): void;
  undo(again: boolean): void;
  /** The core had another text, and that is shown now. */
  differed(): void;
  failed(error: unknown): void;
}

/** One for each time the text is shown. */
export class Raw {
  private readonly view: EditorView;
  /** What the core says about the lines that are drawn. */
  pane!: RawPane;
  private decorations: DecorationSet = Decoration.none;
  private differs = false;

  constructor(private readonly session: Session, parent: HTMLElement, private readonly on: RawActions) {
    const doc = Text.of(this.coreText().split("\n"));
    const { caret } = session.snapshot(0, 0).raw!;
    this.view = new EditorView({
      parent,
      state: EditorState.create({
        doc,
        selection: { anchor: offset(doc, caret) },
        extensions: [
          EditorState.tabSize.of(4),
          keymap.of(KEYS),
          EditorView.contentAttributes.of(() => ({
            "aria-label": STRINGS.rawPane,
            autocorrect: "off",
            autocapitalize: "off",
            spellcheck: "false",
          })),
          EditorView.domEventHandlers({
            // A file is opened, not put into the text.
            drop: (event) => event.dataTransfer?.types.includes("Files") ?? false,
            // From the browser's menu; the keys are caught before.
            beforeinput: (event) => {
              if (!event.inputType.startsWith("history")) return false;
              event.preventDefault();
              this.on.undo(event.inputType === "historyRedo");
              return true;
            },
          }),
          EditorView.exceptionSink.of((error) => this.on.failed(error)),
          EditorView.updateListener.of((update) => this.onUpdate(update)),
          this.marks(),
          THEME,
        ],
      }),
    });
    this.view.dispatch({ effects: EditorView.scrollIntoView(this.view.state.selection.main, { y: "center" }) });
  }

  focus(): void {
    this.view.focus();
  }

  destroy(): void {
    this.view.destroy();
  }

  /** Takes text and caret from the core, after it has changed them. */
  sync(): void {
    const before = this.view.state.doc.toString();
    const after = this.coreText();
    // Only what is different, so that the place in the window stays.
    const most = Math.min(before.length, after.length);
    const start = common(most, (from, to) => before.slice(from, to) === after.slice(from, to));
    const end = common(most - start, (from, to) => {
      return before.slice(before.length - to, before.length - from) ===
        after.slice(after.length - to, after.length - from);
    });
    const insert = Text.of(after.slice(start, after.length - end).split("\n"));
    this.take(this.view.state.changes({ from: start, to: before.length - end, insert }));
  }

  /** After an Apply: the text is the same, what the core says about it is not. */
  applied(): void {
    this.take(this.view.state.changes());
  }

  /** In a new language: the errors are read again, and the caret and the place in the window stay. */
  rewrite(): void {
    this.view.dispatch({ annotations: fromCore.of(true) });
  }

  private take(changes: ChangeSet): void {
    const { caret } = this.session.snapshot(0, 0).raw!;
    this.view.dispatch({
      changes,
      selection: { anchor: offset(changes.apply(this.view.state.doc), caret) },
      annotations: fromCore.of(true),
      scrollIntoView: true,
    });
  }

  /** Whether the core has the text that is seen here. Else it is shown as the core has it. */
  check(): boolean {
    if (this.view.state.doc.toString() === this.coreText()) return true;
    this.sync();
    return false;
  }

  /** With the lines as the core counts them: a single carriage return ends none. */
  private coreText(): string {
    return this.session.rawText()!.replaceAll("\r\n", "\n");
  }

  private marks() {
    // deno-lint-ignore no-this-alias
    const raw = this;
    return ViewPlugin.define((view) => {
      raw.read(view);
      return {
        update(update: ViewUpdate) {
          const own = !update.transactions.some((transaction) => transaction.annotation(fromCore));
          if (own && update.docChanged) raw.send(update.startState.doc, update.changes);
          if (own && (update.docChanged || update.selectionSet)) raw.moveCaret(update.state);
          if (update.docChanged || update.selectionSet || update.viewportChanged || !own) raw.read(update.view);
        },
      };
    }, { decorations: () => this.decorations });
  }

  private onUpdate(update: ViewUpdate): void {
    if (this.differs) {
      this.differs = false;
      // Not inside an update of CodeMirror.
      queueMicrotask(() => {
        if (!this.view.dom.isConnected) return;
        this.sync();
        this.on.differed();
      });
    }
    if (update.transactions.some((transaction) => transaction.annotation(fromCore))) return;
    if (update.docChanged || update.selectionSet) this.on.changed();
  }

  /** From last to first, so that a change does not move the place of the next one. */
  private send(before: Text, changes: ChangeSet): void {
    const list: [from: Place, to: Place, text: string][] = [];
    const lineEnd = this.session.usesCrlf() ? "\r\n" : "\n";
    changes.iterChanges((from, to, _from, _to, inserted) => {
      list.push([place(before, from), place(before, to), inserted.toJSON().join(lineEnd)]);
    });
    for (const [from, to, text] of list.reverse()) {
      if (this.session.editBuffer(from.line, from.column, to.line, to.column, text)) this.differs = true;
    }
  }

  private moveCaret(state: EditorState): void {
    const { line, column } = place(state.doc, state.selection.main.head);
    const { caret } = this.session.snapshot(0, 0).raw!;
    // Told where it already is, the core would begin a new undo step.
    if (caret.line !== line || caret.column !== column) this.session.moveCaret(line, column);
  }

  /** What the core says about the lines in the window. */
  private read(view: EditorView): void {
    const { doc } = view.state;
    const first = doc.lineAt(view.viewport.from).number;
    const last = doc.lineAt(view.viewport.to).number;
    this.pane = this.session.snapshot(first - 1, last).raw!;
    const found: Range<Decoration>[] = [];
    if (this.pane.total_lines !== doc.lines) this.differs = true;
    this.pane.lines.forEach(({ text, colors, selected, error }, index) => {
      if (first + index > doc.lines) return;
      const line = doc.line(first + index);
      if (line.text !== text) this.differs = true;
      if (selected || error) {
        const attributes = error ? { "data-mark": "✖", title: error } : undefined;
        found.push(Decoration.line({ class: selected ? "bg-selected" : "", attributes }).range(line.from));
      }
      // In another text they could be past its end.
      if (line.text === text) {
        for (const { start, end, kind } of colors) found.push(COLOR[kind].range(line.from + start, line.from + end));
      }
      if (this.pane.whitespace_shown) {
        for (let at = line.text.replace(/[ \t]+$/, "").length; at < line.length; at++) {
          if (line.text[at] === "\t") found.push(TAB[at % 2].range(line.from + at, line.from + at + 1));
          else if (line.text[at] === " ") found.push(SPACE.range(line.from + at, line.from + at + 1));
        }
      }
    });
    this.decorations = Decoration.set(found, true);
  }

  /** The reason of the error on the caret's line. */
  get reason(): string | null {
    const { line } = this.pane.caret;
    return this.session.snapshot(line, line + 1).raw?.lines[0]?.error ?? null;
  }

  /** As people count: both from 1, the column in characters. */
  get place(): string {
    const { line, column } = this.pane.caret;
    const { text } = this.view.state.doc.line(Math.min(line + 1, this.view.state.doc.lines));
    return `${line + 1}:${[...text.slice(0, column)].length + 1}`;
  }
}

/** How many of `most` characters are the same. Long pieces first: one by one takes far longer. */
function common(most: number, same: (from: number, to: number) => boolean): number {
  let at = 0;
  for (let step = 1 << 16; step >= 1; step >>= 1) {
    while (at + step <= most && same(at, at + step)) at += step;
  }
  return at;
}

function place(doc: Text, at: number): Place {
  const line = doc.lineAt(at);
  return { line: line.number - 1, column: at - line.from };
}

function offset(doc: Text, { line, column }: Place): number {
  const { from, to } = doc.line(Math.min(line + 1, doc.lines));
  return Math.min(to, from + column);
}

const COLOR = Object.fromEntries(
  Object.entries(COLORS).map(([kind, look]) => [kind, Decoration.mark({ class: look })]),
) as Record<ColorKind, Decoration>;
const SPACE = Decoration.mark({ class: "cm-space" });
/** Two that differ, or the browser gets one arrow for all tabs in a row. */
const TAB = [0, 1].map((side) => Decoration.mark({ class: "cm-tab", attributes: { "data-side": String(side) } }));

// Only what the browser cannot do itself, since it has only the lines near the window: moving
// further than those, all of the text, and deleting. The rest it does as in any other field.

type Move = (view: EditorView, forward: boolean) => number;
const page: Move = (view, forward) => {
  const { main } = view.state.selection;
  const height = view.scrollDOM.clientHeight - view.defaultLineHeight;
  return view.moveVertically(EditorSelection.cursor(main.head, main.assoc, undefined, main.goalColumn), forward, height)
    .head;
};
const line: Move = (view, forward) => {
  const { head } = view.state.selection.main;
  const { from, to } = view.state.doc.lineAt(head);
  return forward ? to : from;
};
const all: Move = (view, forward) => forward ? view.state.doc.length : 0;

function mover(key: string, move: Move, forward: boolean): KeyBinding {
  const go = (select: boolean) => (view: EditorView) => {
    const head = move(view, forward);
    const { anchor } = view.state.selection.main;
    view.dispatch({ selection: { anchor: select ? anchor : head, head }, scrollIntoView: true, userEvent: "select" });
    return true;
  };
  return { key, run: go(false), shift: go(true) };
}

function deleter(key: string, forward: boolean, word: boolean): KeyBinding {
  return {
    key,
    run: (view) => {
      const { main } = view.state.selection;
      const to = word ? view.moveByGroup(main, forward).head : view.moveByChar(main, forward).head;
      const [from, end] = main.empty ? [Math.min(main.head, to), Math.max(main.head, to)] : [main.from, main.to];
      if (from < end) {
        view.dispatch({
          changes: { from, to: end },
          selection: { anchor: from },
          scrollIntoView: true,
          userEvent: "delete",
        });
      }
      return true;
    },
  };
}

const put = (text: string) => (view: EditorView) => {
  view.dispatch(view.state.replaceSelection(view.state.toText(text)), { scrollIntoView: true, userEvent: "input" });
  return true;
};

const KEYS: KeyBinding[] = [
  { key: "Enter", run: put("\n"), shift: put("\n") },
  { key: "Tab", run: put("\t") },
  {
    key: "Mod-a",
    run: (view) => {
      view.dispatch({ selection: { anchor: 0, head: view.state.doc.length }, userEvent: "select" });
      return true;
    },
  },
  mover("PageUp", page, false),
  mover("PageDown", page, true),
  mover("Home", line, false),
  mover("End", line, true),
  mover("Mod-Home", all, false),
  mover("Mod-End", all, true),
  mover("Cmd-ArrowUp", all, false),
  mover("Cmd-ArrowDown", all, true),
  { ...deleter("Backspace", false, false), shift: deleter("Backspace", false, false).run },
  deleter("Delete", true, false),
  { ...deleter("Ctrl-Backspace", false, true), mac: "Alt-Backspace" },
  { ...deleter("Ctrl-Delete", true, true), mac: "Alt-Delete" },
];

const THEME = EditorView.theme({
  "&": { height: "100%", backgroundColor: "transparent", color: "var(--color-text)" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "20px" },
  ".cm-content": { padding: "4px 0", caretColor: "var(--color-accent)" },
  ".cm-line": { position: "relative", padding: "0 8px 0 20px" },
  ".cm-line[data-mark]::before": {
    content: "attr(data-mark)",
    position: "absolute",
    left: "4px",
    color: "var(--color-error)",
  },
  ".cm-line::selection, .cm-line ::selection": {
    backgroundColor: "color-mix(in srgb, var(--color-accent) 40%, transparent)",
  },
  ".cm-space": {
    backgroundImage: "radial-gradient(circle, var(--color-muted) 1px, transparent 1.5px)",
    backgroundSize: "1ch 100%",
  },
  ".cm-tab": { position: "relative" },
  ".cm-tab::before": { content: "'→'", position: "absolute", left: "0", color: "var(--color-muted)" },
}, { dark: true });
