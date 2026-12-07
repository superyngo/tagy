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

export type RowState = "default" | "selected" | "dimmed" | "subtle";

const INDENT = ["pl-1", "pl-4", "pl-7", "pl-10", "pl-13"] as const;
const DISCLOSURE = { expanded: "▾", collapsed: "▸" } as const;

/// One Document tree View row: indent by depth, optional disclosure triangle (Elements with
/// children only), CDATA marker, severity mark, one line of label text.
export function TreeRow(
  props: {
    depth: number;
    label: string;
    state: RowState;
    disclosure?: "expanded" | "collapsed";
    cdata?: boolean;
    severity?: Severity;
  },
): Markup {
  const background = props.state === "selected" ? "bg-selected" : "";
  const color = props.state === "dimmed" ? "text-dim" : props.state === "subtle" ? "text-muted" : "text-text";
  return (
    <div
      class={`flex h-5 items-center gap-1 rounded-control pr-1 text-body ${
        INDENT[Math.min(props.depth, 4)]
      } ${background} ${color}`}
    >
      <span class="w-3 shrink-0 text-dim">{props.disclosure ? DISCLOSURE[props.disclosure] : ""}</span>
      {props.severity ? <SeverityMark level={props.severity} /> : null}
      {props.cdata ? <span class="shrink-0 text-micro text-dim">CDATA</span> : null}
      <span class="truncate font-mono">{props.label}</span>
    </div>
  );
}

/// One row of the Detail panel's Attribute key-value table.
export function DetailField(props: { name: string; value: string; editing?: boolean }): Markup {
  return (
    <div class="flex items-center gap-2 px-1 py-0.5 text-label">
      <span class="w-16 shrink-0 truncate text-muted">{props.name}</span>
      {props.editing
        ? <InlineField value={props.value} />
        : <span class="truncate font-mono text-text">{props.value}</span>}
    </div>
  );
}

/// An editable text box: Wrap's pre-filled tag, Insert's template, or a Detail field being
/// edited. The accent border marks it as live input, not a label.
export function InlineField(props: { value: string }): Markup {
  return (
    <span class="rounded-control border border-accent bg-panel px-1 font-mono text-body text-text">
      {props.value}
    </span>
  );
}

/// A ghost row that adds a new item in place: "+ Attribute" in the Detail panel.
export function GhostRow(props: { label: string }): Markup {
  return (
    <div class="flex items-center gap-1 rounded-control border border-dashed border-border px-1 py-0.5 text-label text-dim">
      <span>+ {props.label}</span>
    </div>
  );
}

/// The Detail panel's content for a selected Text node: its whole text, not a key-value table.
export function TextPanel(props: { text: string }): Markup {
  return <div class="whitespace-pre-wrap px-1 py-0.5 text-body text-text">{props.text}</div>;
}

/// An Element's Trailing comment, shown at the end of its Detail panel content — not a row
/// of its own.
export function TrailingComment(props: { text: string }): Markup {
  return <div class="truncate px-1 py-0.5 font-mono text-label text-dim">{props.text}</div>;
}

/// One line of the Raw pane's Document buffer. `highlight` marks the selected Node's source
/// span; `tail` marks Trailing whitespace (· for a space, → for a tab) when that toggle is on.
export function RawLine(props: { text: string; highlight?: boolean; tail?: string }): Markup {
  return (
    <div class={`flex truncate px-1 font-mono text-body ${props.highlight ? "bg-selected" : ""} text-text`}>
      <span class="truncate">{props.text}</span>
      {props.tail ? <span class="text-dim">{props.tail}</span> : null}
    </div>
  );
}

/// An Intent refused with a reason (Remark, Wrap, Insert/paste). The document stays unchanged.
export function Refusal(props: { reason: string }): Markup {
  return (
    <div class="flex items-center gap-2 rounded-control px-1 py-0.5 text-label">
      <SeverityMark level="error" />
      <span class="truncate text-text">{props.reason}</span>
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

/// A labeled action (Repair's Accept / Decline).
export function Button(props: { children: Child; variant: "primary" | "secondary" }): Markup {
  const style = props.variant === "primary" ? "bg-accent text-accent-ink" : "border border-border text-muted";
  return (
    <div class={`inline-flex h-7 items-center justify-center rounded-control px-3 text-label font-semibold ${style}`}>
      {props.children}
    </div>
  );
}

/// One error in the Repair proposal: location, reason. Always an error — not-well-formed has one severity.
export function RepairErrorRow(props: { location: string; reason: string }): Markup {
  return (
    <div class="flex items-center gap-2 rounded-control px-1 py-0.5 text-label">
      <SeverityMark level="error" />
      <span class="w-12 shrink-0 font-mono text-dim">{props.location}</span>
      <span class="truncate text-text">{props.reason}</span>
    </div>
  );
}

const DIFF_PREFIX = { context: " ", add: "+", remove: "-" } as const;

/// One line of the Repair proposal's diff: the changed lines highlighted, the rest as context.
export function DiffLine(props: { kind: "context" | "add" | "remove"; text: string }): Markup {
  const style = props.kind === "add"
    ? "bg-added/15 text-added"
    : props.kind === "remove"
    ? "bg-error/15 text-error"
    : "text-muted";
  return (
    <div class={`flex gap-2 truncate px-1 font-mono text-label ${style}`}>
      <span class="w-3 shrink-0">{DIFF_PREFIX[props.kind]}</span>
      <span class="truncate">{props.text}</span>
    </div>
  );
}

/// The Document tree's search/filter strip: query, match position, next/previous, filter and
/// hide-comments toggles. View state only; it never changes the document.
export function SearchBar(
  props: { query: string; matchIndex: number; matchCount: number; filterOn?: boolean; commentsHidden?: boolean },
): Markup {
  const chip = (on?: boolean) =>
    `shrink-0 rounded-control border px-1.5 text-micro font-semibold ${
      on ? "border-accent bg-selected text-accent" : "border-border text-muted"
    }`;
  return (
    <div class="flex items-center gap-1 border-b border-border bg-surface px-1 py-1 text-label">
      <div class="flex-1 truncate rounded-control border border-border bg-panel px-1.5 py-0.5 text-text">
        {props.query}
      </div>
      <span class="shrink-0 text-micro text-muted">{props.matchIndex}/{props.matchCount}</span>
      <span class="shrink-0 text-dim">▴</span>
      <span class="shrink-0 text-dim">▾</span>
      <span class={chip(props.filterOn)}>Filter</span>
      <span class={chip(props.commentsHidden)}>Hide comments</span>
    </div>
  );
}
