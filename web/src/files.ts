// How a file is opened and written. Nothing else knows.
//
// Chrome and Edge give a handle to the file itself, but only over https or on this computer. Any
// other browser gives its content once, and saving makes a download.

/** To tell that another program wrote the file. */
type Stamp = { modified: number; size: number };

export interface PickedFile {
  name: string;
  size: number;
  read(): Promise<Uint8Array>;
  /** The file itself, where the browser gives it. */
  handle?: FileSystemFileHandle;
  /** From the disk, unlike the example. */
  onDisk: boolean;
}

export type Saved = "written" | "downloaded" | "changed" | "cancelled" | "not allowed" | { failed: string };

// Not in TypeScript's own declarations: only Chromium has them.
type Picker = (options?: object) => Promise<FileSystemFileHandle>;
interface Chromium {
  showOpenFilePicker?: (options?: object) => Promise<FileSystemFileHandle[]>;
  showSaveFilePicker?: Picker;
  launchQueue?: { setConsumer(take: (launch: { files?: FileSystemFileHandle[] }) => void): void };
}
interface Writable extends FileSystemFileHandle {
  requestPermission?(options: { mode: "readwrite" }): Promise<PermissionState>;
}
interface DroppedItem extends DataTransferItem {
  getAsFileSystemHandle?(): Promise<FileSystemHandle | null>;
}
const chromium = globalThis as unknown as Chromium;
/** The ends of the names of files that open, by type; build.ts puts them here, from the core. */
declare const FILES: { "application/xml": string[]; "text/html": string[]; "text/markdown": string[] };
const TYPES = { types: [{ description: "XML, HTML, Markdown", accept: FILES }] };

const wasCancelled = (error: unknown) => error instanceof DOMException && error.name === "AbortError";

function fromFile(file: File, handle?: FileSystemFileHandle): PickedFile {
  return {
    name: file.name,
    size: file.size,
    read: async () => new Uint8Array(await file.arrayBuffer()),
    handle,
    onDisk: true,
  };
}

/** `null` when the user picks none. */
export async function pick(): Promise<PickedFile | null> {
  if (chromium.showOpenFilePicker) {
    try {
      const [handle] = await chromium.showOpenFilePicker(TYPES);
      return fromFile(await handle.getFile(), handle);
    } catch (error) {
      if (wasCancelled(error)) return null;
      throw error;
    }
  }
  const input = document.createElement("input");
  input.type = "file";
  input.accept = Object.values(FILES).join();
  return await new Promise((resolve) => {
    input.addEventListener("change", () => resolve(input.files?.[0] ? fromFile(input.files[0]) : null));
    input.addEventListener("cancel", () => resolve(null));
    input.click();
  });
}

/** To be called in the `drop` event itself: what was dropped is gone after it. */
export function dropped(data: DataTransfer): Promise<PickedFile | null> {
  const item: DroppedItem | undefined = [...data.items].find((item) => item.kind === "file");
  const file = item?.getAsFile();
  if (!item || !file) return Promise.resolve(null);
  const handle = item.getAsFileSystemHandle?.() ?? Promise.resolve(null);
  return handle.then((handle) => fromFile(file, handle?.kind === "file" ? handle as FileSystemFileHandle : undefined));
}

/** Gives the file that the installed page was started with, from the file manager. */
export function launched(take: (picked: Promise<PickedFile>) => void): void {
  chromium.launchQueue?.setConsumer(({ files }) => {
    const handle = files?.[0];
    if (handle) take(handle.getFile().then((file) => fromFile(file, handle)));
  });
}

/** The file that is open. */
export class OpenFile {
  private stamp: Stamp | null = null;
  private constructor(readonly picked: PickedFile) {}

  get name(): string {
    return this.picked.name;
  }

  static async read(picked: PickedFile): Promise<[OpenFile, Uint8Array]> {
    const file = new OpenFile(picked);
    if (picked.handle) {
      // Again, since the user may have answered a question in between.
      const now = await picked.handle.getFile();
      file.stamp = stampOf(now);
      return [file, new Uint8Array(await now.arrayBuffer())];
    }
    return [file, await picked.read()];
  }

  /** `overwrite`: also when another program changed the file. */
  async save(bytes: Uint8Array, overwrite: boolean): Promise<Saved> {
    try {
      if (!this.picked.handle && chromium.showSaveFilePicker) {
        this.picked.handle = await chromium.showSaveFilePicker({ ...TYPES, suggestedName: this.name });
        this.picked.name = this.picked.handle.name;
        this.stamp = null;
      }
      const handle: Writable | undefined = this.picked.handle;
      if (!handle) {
        download(this.name, bytes);
        return "downloaded";
      }
      if (await handle.requestPermission?.({ mode: "readwrite" }) === "denied") return "not allowed";
      if (!overwrite && this.stamp) {
        const now = stampOf(await handle.getFile());
        if (now.modified !== this.stamp.modified || now.size !== this.stamp.size) return "changed";
      }
      // The browser writes beside the file and puts it in place on `close`.
      const writable = await handle.createWritable();
      await writable.write(bytes as Uint8Array<ArrayBuffer>);
      await writable.close();
      this.stamp = stampOf(await handle.getFile());
      return "written";
    } catch (error) {
      if (wasCancelled(error)) return "cancelled";
      if (error instanceof DOMException && error.name === "NotAllowedError") return "not allowed";
      return { failed: error instanceof Error ? error.message : String(error) };
    }
  }
}

const stampOf = (file: File): Stamp => ({ modified: file.lastModified, size: file.size });

export function download(name: string, bytes: Uint8Array): void {
  const isOf = ([, ends]: [string, string[]]) => ends.some((end) => name.toLowerCase().endsWith(end));
  const type = Object.entries(FILES).find(isOf)?.[0] ?? "application/xml";
  const url = URL.createObjectURL(new Blob([bytes as Uint8Array<ArrayBuffer>], { type }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  // The browser reads it after the click; a minute is enough to start.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
