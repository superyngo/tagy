import type { Child, Markup } from "@design/jsx/jsx-runtime";
import { type Severity, SeverityMark } from "./shell.tsx";

/// Shown around the one control the keyboard acts on. The same ring everywhere.
export function FocusRing(props: { children: Child }): Markup {
  return <div class="rounded-control outline-2 outline-offset-1 outline-accent">{props.children}</div>;
}

export type ToolState = "default" | "hover" | "disabled";

/// A quiet button of the header.
export function ToolButton(props: { label: string; state?: ToolState }): Markup {
  const style = props.state === "disabled" ? "text-dim" : props.state === "hover" ? "bg-hover text-text" : "text-text";
  return (
    <span class={`inline-flex h-6 shrink-0 items-center rounded-control px-2 text-label max-sm:px-1.5 ${style}`}>
      {props.label}
    </span>
  );
}

/// Which view is shown: the Document tree or the text (Raw pane).
export function ViewSwitch(props: { view: "tree" | "text"; noTree?: boolean }): Markup {
  return (
    <Segments>
      <Segment label="Tree" on={props.view === "tree"} off={props.noTree} />
      <Segment label="Text" on={props.view === "text"} />
    </Segments>
  );
}

/// Each language by its own name, so that it is found on a screen in the other one.
export function LanguageSwitch(props: { language: "en" | "zh-TW" }): Markup {
  return (
    <Segments>
      <Segment label="English" on={props.language === "en"} />
      <Segment label="中文" on={props.language === "zh-TW"} />
    </Segments>
  );
}

/// One of a few, all in sight. The children are `Segment`s.
function Segments(props: { children: Child }): Markup {
  return (
    <span class="inline-flex shrink-0 overflow-hidden rounded-control border border-border text-label leading-5">
      {props.children}
    </span>
  );
}

function Segment(props: { label: string; on: boolean; off?: boolean }): Markup {
  const style = props.on ? "bg-selected font-semibold text-accent" : props.off ? "text-dim" : "text-muted";
  return <span class={`px-2 ${style}`}>{props.label}</span>;
}

/// The top row: file name, its unsaved mark, what can be done with the whole file. In a window below
/// 640 px it is tighter, so that the name keeps some room.
export function Header(
  props: { file: string; unsaved?: boolean; canUndo?: boolean; view: "tree" | "text"; noTree?: boolean },
): Markup {
  return (
    <div class="flex h-9 shrink-0 items-center gap-1 border-b border-border bg-surface px-2 max-sm:gap-0 max-sm:px-1">
      <span class="truncate pr-1 text-body font-semibold text-text">{props.file}</span>
      {props.unsaved ? <span class="shrink-0 text-caption text-accent">●</span> : null}
      <span class="w-2 shrink-0 max-sm:w-1" />
      <ToolButton label="Open" />
      <ToolButton label="Save" state={props.unsaved ? "default" : "disabled"} />
      <span class="mx-1 h-4 w-px shrink-0 bg-border max-sm:mx-0.5" />
      <ToolButton label="Undo" state={props.canUndo ? "default" : "disabled"} />
      <ToolButton label="Redo" state="disabled" />
      <span class="flex-1" />
      <ViewSwitch view={props.view} noTree={props.noTree} />
      <ToolButton label="?" />
    </div>
  );
}

/// How many Problems there are, with the sign of the most severe; a click opens and closes their
/// list. Not there without any.
export function ProblemCount(props: { count: number; worst?: Severity; open?: boolean }): Markup {
  return (
    <span
      class={`inline-flex h-5 shrink-0 items-center gap-1 rounded-control px-1.5 text-label text-text ${
        props.open ? "bg-selected" : ""
      }`}
    >
      <SeverityMark level={props.worst ?? "warning"} />
      {String(props.count)}
    </span>
  );
}

/// The bottom row: why something was refused, or what was done; at its end the number of Problems.
/// It grows with a text of more lines.
export function StatusRow(
  props: { children?: Child; problems?: number; worst?: Severity; open?: boolean },
): Markup {
  return (
    <div class="flex min-h-7 shrink-0 items-center gap-2 border-t border-border bg-surface px-2 py-1 text-label text-muted">
      {props.children ?? ""}
      <span class="flex-1" />
      {props.problems ? <ProblemCount count={props.problems} worst={props.worst} open={props.open} /> : null}
    </div>
  );
}

export type MenuItem = { label: string; key: string; state?: "hover" | "disabled" };

/// A menu of actions, in groups, each with its key.
export function Menu(props: { groups: MenuItem[][] }): Markup {
  const style = (item: MenuItem) =>
    item.state === "disabled" ? "text-dim" : item.state === "hover" ? "bg-hover text-text" : "text-text";
  return (
    <div class="w-52 rounded-panel border border-border bg-surface p-1 font-sans shadow-menu">
      {props.groups.map((group, index) => (
        <div class={index > 0 ? "mt-1 border-t border-border pt-1" : ""}>
          {group.map((item) => (
            <div class={`flex h-6 items-center justify-between rounded-control px-2 text-label ${style(item)}`}>
              <span>{item.label}</span>
              <span class="font-mono text-caption text-muted">{item.key}</span>
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}

/// A question or a failure in front of the page. Its buttons are the children; the one that
/// `Enter` presses is primary and comes last.
export function Dialog(props: { title: string; text: string; children: Child }): Markup {
  return (
    <div class="w-72 rounded-panel border border-border bg-surface p-3 font-sans shadow-menu">
      <div class="text-label font-semibold text-text">{props.title}</div>
      <p class="mt-1 text-label text-muted">{props.text}</p>
      <div class="mt-3 flex justify-end gap-2">{props.children}</div>
    </div>
  );
}

/// What the page shows without a file. `dropping`: a file is held over it.
export function StartPanel(props: { dropping?: boolean; children: Child }): Markup {
  return (
    <div
      class={`m-4 flex flex-1 flex-col items-center justify-center gap-3 rounded-panel border border-dashed ${
        props.dropping ? "border-accent bg-selected" : "border-border"
      }`}
    >
      {props.children}
    </div>
  );
}

/// Where a dragged Node would land, shown on the row under the pointer: a line above or below it that
/// starts at the depth the Node would get, or a frame for "inside". The child is one `TreeRow`.
export function DropRow(
  props: { drop: "before" | "after" | "inside"; depth?: number; children: Child },
): Markup {
  if (props.drop === "inside") {
    return <div class="rounded-control bg-hover outline-2 -outline-offset-2 outline-accent">{props.children}</div>;
  }
  return (
    <div class="relative">
      {props.children}
      <span
        class={`absolute right-1 h-0.5 bg-accent ${props.drop === "before" ? "-top-px" : "-bottom-px"}`}
        style={`left:${(props.depth ?? 0) * 12 + 4}px`}
      >
        <span class="absolute -top-0.5 -left-1 size-1.5 rounded-full border border-accent bg-panel" />
      </span>
    </div>
  );
}

/// What is being dragged, beside the pointer: the label of the Node, or how many there are.
export function DragChip(props: { label: string }): Markup {
  return (
    <span class="inline-block max-w-48 truncate rounded-control border border-border bg-surface px-1.5 font-mono text-label text-text shadow-menu">
      {props.label}
    </span>
  );
}
