// The look of each Syntax color, in the tree and in the Raw pane.

import type { ColorKind } from "./types.ts";

export const COLORS: Record<ColorKind, string> = {
  Tag: "text-syntax-tag",
  Name: "text-syntax-name",
  Value: "text-syntax-value",
  Mark: "text-muted",
  Comment: "text-muted italic",
  Declaration: "text-muted",
  Heading: "font-semibold text-syntax-tag",
};
