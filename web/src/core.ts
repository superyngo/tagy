// The core, with types. A Refusal is returned; what is thrown is a failure, except by `open`.

import init, { Session as WasmSession } from "../../crates/tagy-ffi/pkg/tagy_ffi.js";
import type { Language } from "./strings.ts";
import type { DropPlace, DropZone, Intent, NodeId, Problem, Range, Refusal, Snapshot } from "./types.ts";

export interface Session {
  dispatch(intent: Intent): Refusal | null;
  editBuffer(fromLine: number, fromColumn: number, toLine: number, toColumn: number, text: string): Refusal | null;
  moveCaret(line: number, column: number): Refusal | null;
  /** Rows of the tree or the Repair, or lines of the Raw pane. */
  snapshot(from: number, to: number): Snapshot;
  /** Entries of the Problems list, as the last check found them. */
  problems(from: number, to: number): Problem[];
  rawText(): string | undefined;
  /** The rows that go when `moved` is dragged, with those of its comments and of the other selected Nodes. */
  dragged(moved: NodeId): Range | Refusal;
  /**
   * Where `moved` would go, with the other selected Nodes when it is one of them: over `zone` of the
   * row `row`, or below the tree when `row` is past the last. `depth` is how far in the pointer is.
   * `null` where nothing would happen.
   */
  dropAt(moved: NodeId, row: number, zone: DropZone, depth: number): DropPlace | Refusal | null;
  copy(id: NodeId): string | Refusal;
  /** Takes the Node out, with its comments, and gives their text. */
  cut(id: NodeId): string | Refusal;
  checkNewAttribute(id: NodeId, name: string): Refusal | null;
  /** Whether what is inserted at the only Element at the top is meant for its inside. */
  hasRoot(): boolean;
  /** What to propose as the tag of a Wrap that the user did not ask for; empty when there is nothing. */
  hasFixedNames(): boolean;
  wrapTag(): string;
  usesCrlf(): boolean;
  bytes(): Uint8Array;
  markSaved(): void;
  /** The language of what is refused, and of the errors, from now on. */
  setLanguage(language: Language): void;
  /** Gives the memory back; the Session cannot be used after. */
  free(): void;
}

/** The name of the core's file; build.ts puts it here. */
declare const CORE: string;

/** Before anything else. The page finds the core beside itself; a test gives its bytes. */
export async function start(wasm?: BufferSource): Promise<void> {
  await init({ module_or_path: wasm ?? new URL(CORE, import.meta.url) });
}

/** Throws a `LoadError`. */
export function open(bytes: Uint8Array, fileName: string, language: Language = "en"): Session {
  return WasmSession.open(bytes, fileName, language);
}
