import type { Child, Markup } from "@design/jsx/jsx-runtime";

/// The terminal program: a grid of letters, `columns` wide. The children are `TerminalLine`s.
export function Terminal(props: { columns: number; children: Child }): Markup {
  return (
    <div
      class="overflow-hidden rounded-panel border border-border bg-panel p-2 font-mono text-body text-text shadow-panel"
      style={`width:calc(${props.columns}ch + 18px)`}
    >
      {props.children}
    </div>
  );
}

/// One line. `dim` comes after `text`, paler; a `selected` one is reversed up to the edge.
export function TerminalLine(
  props: { text?: string; dim?: string; bold?: boolean; selected?: boolean },
): Markup {
  const style = props.selected ? "bg-text text-panel" : props.bold ? "font-semibold" : "";
  return (
    <div class={`h-[1lh] overflow-hidden whitespace-pre ${style}`}>
      {props.text ?? ""}
      {props.dim ? <span class={props.selected ? "" : "text-dim"}>{props.dim}</span> : null}
    </div>
  );
}
