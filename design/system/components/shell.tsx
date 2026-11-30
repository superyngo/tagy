import type { Child, Markup } from "@design/jsx/jsx-runtime";

export type Severity = "error" | "warning" | "info";
export const SEVERITIES = ["error", "warning", "info"] as const satisfies readonly Severity[];

function severityGlyph(level: Severity): string {
  switch (level) {
    case "error":
      return "✖";
    case "warning":
      return "▲";
    case "info":
      return "●";
  }
}

function severityColor(level: Severity): string {
  switch (level) {
    case "error":
      return "text-error";
    case "warning":
      return "text-warning";
    case "info":
      return "text-info";
  }
}

/// The severity mark shown on a View row or Problems list entry.
export function SeverityMark(props: { level: Severity }): Markup {
  return <span class={`${severityColor(props.level)} text-caption leading-none`}>{severityGlyph(props.level)}</span>;
}

/// The app window frame a shell-layout option is drawn inside. Explicit size keeps the
/// screenshot stable; it stands for a scaled-down browser/app window, not a literal pixel size.
export function AppWindow(props: { width: number; height: number; children: Child }): Markup {
  return (
    <div
      class="flex flex-col overflow-hidden rounded-panel border border-border bg-panel font-sans text-text shadow-panel"
      style={`width:${props.width}px;height:${props.height}px`}
    >
      {props.children}
    </div>
  );
}

/// A named region inside the app window (Document tree, Detail panel, Problems list, Raw pane).
export function Region(props: { title: string; grow?: boolean; children: Child }): Markup {
  return (
    <div class={`flex flex-col overflow-hidden border-border ${props.grow ? "flex-1" : ""}`}>
      <div class="border-b border-border bg-surface px-2 py-1 text-micro font-semibold tracking-wide text-muted uppercase">
        {props.title}
      </div>
      <div class="flex-1 overflow-hidden bg-panel p-1">{props.children}</div>
    </div>
  );
}

/// The tag-path strip above the main content, shared by Document tree and Raw pane.
export function Breadcrumb(props: { path: string[] }): Markup {
  return (
    <div class="flex items-center gap-1 overflow-hidden border-b border-border bg-surface px-2 py-1 text-label">
      {props.path.map((segment, index) => (
        <>
          {index > 0 ? <span class="text-dim">›</span> : null}
          <span class={index === props.path.length - 1 ? "font-semibold text-accent" : "text-muted"}>{segment}</span>
        </>
      ))}
    </div>
  );
}

export type RowState = "default" | "selected" | "dimmed";

const INDENT = ["pl-1", "pl-4", "pl-7", "pl-10", "pl-13"] as const;

/// One Document tree View row: indent by depth, optional severity mark, one line of label text.
export function TreeRow(props: { depth: number; label: string; state: RowState; severity?: Severity }): Markup {
  const background = props.state === "selected" ? "bg-selected" : "";
  const color = props.state === "dimmed" ? "text-dim" : "text-text";
  return (
    <div
      class={`flex h-5 items-center gap-1 rounded-control pr-1 text-body ${
        INDENT[Math.min(props.depth, 4)]
      } ${background} ${color}`}
    >
      {props.severity ? <SeverityMark level={props.severity} /> : null}
      <span class="truncate font-mono">{props.label}</span>
    </div>
  );
}

/// One row of the Detail panel's Attribute key-value table.
export function DetailField(props: { name: string; value: string }): Markup {
  return (
    <div class="flex gap-2 px-1 py-0.5 text-label">
      <span class="w-16 shrink-0 truncate text-muted">{props.name}</span>
      <span class="truncate font-mono text-text">{props.value}</span>
    </div>
  );
}

/// One Problems list entry: severity mark, message, selectable.
export function ProblemRow(props: { severity: Severity; message: string; state?: RowState }): Markup {
  const background = props.state === "selected" ? "bg-selected" : "";
  return (
    <div class={`flex items-center gap-1 rounded-control px-1 py-0.5 text-label ${background}`}>
      <SeverityMark level={props.severity} />
      <span class="truncate text-text">{props.message}</span>
    </div>
  );
}
