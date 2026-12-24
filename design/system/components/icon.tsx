import type { Markup } from "@design/jsx/jsx-runtime";
import { COLOR } from "../theme.ts";

/// `rounded` is what a browser tab and a dock show; `circle` is the most a system cuts away. `square` is for a
/// system that cuts it by itself.
export type IconShape = "rounded" | "circle" | "square";

/// The app icon on a 512 grid: the first letter of tagy between the brackets of a tag.
/// What matters stays in the middle circle of 80%, so no system cuts it.
export function AppIcon(props: { size: number; shape?: IconShape }): Markup {
  return (
    <svg class="block shrink-0" width={props.size} height={props.size} viewBox="0 0 512 512" aria-hidden="true">
      {props.shape === "circle"
        ? <circle cx="256" cy="256" r="256" fill={COLOR.selected} />
        : <rect width="512" height="512" rx={props.shape === "square" ? 0 : 112} fill={COLOR.selected} />}
      <g fill="none" stroke-width="48" stroke-linecap="round" stroke-linejoin="round">
        <path d="M154 176 L82 256 L154 336 M358 176 L430 256 L358 336" stroke={COLOR.accent} />
        <path d="M246 152 V312 Q246 356 302 352 M212 212 H300" stroke={COLOR.text} />
      </g>
    </svg>
  );
}
