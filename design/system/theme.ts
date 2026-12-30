// The single source of design values. tokens.ts emits each group into Tailwind's @theme,
// so `COLOR.panel` becomes `bg-panel`, `TEXT.caption` becomes `text-caption`, and so on.
// Name tokens by role, never by value.

export const COLOR = {
  // Sheet (the light page around mock-ups)
  sheet: "#f6f6f4",
  ink: "#1c1c1a",
  rule: "#dcdcd6",
  note: "#70706a",
  // App theme (inside mock-ups): a dark tree/code editor surface.
  panel: "#14161a",
  surface: "#1b1e23",
  hover: "#262a31",
  selected: "#203044",
  border: "#2b2f37",
  text: "#e8e9ec",
  muted: "#9a9ea8",
  dim: "#5e636d",
  accent: "#5fb0e0",
  accentInk: "#0b1b24",
  // Problem severity: error ✖, warning ▲, info ●.
  error: "#e0665f",
  warning: "#d9a63e",
  info: "#5fb0e0",
  // Repair diff: an added line. A removed line reuses `error`.
  added: "#5fb876",
  // Syntax colors, three candidates (O76); two go when the owner has chosen. The lowest contrast,
  // on `selected`: A 6.2, B 6.0, C 7.0. Marks, comments and Declarations are `muted`, 5.0.
  syntaxATag: "#9db2f2",
  syntaxAName: "#a9b0c0",
  syntaxAValue: "#a9c48f",
  syntaxBTag: "#c79bf0",
  syntaxBName: "#6fc3b8",
  syntaxBValue: "#dca67a",
  // Stand for the terminal's own blue and green, which its theme decides.
  terminalBlue: "#6c9ef8",
  terminalGreen: "#7fc77f",
} as const;

export type ColorToken = keyof typeof COLOR;

/// Text sizes with their line heights: [size, line-height].
export const TEXT = {
  micro: ["10px", "1"],
  caption: ["11px", "1"],
  label: ["12px", "16px"],
  body: ["13px", "18px"],
  title: ["15px", "20px"],
  heading: ["24px", "28px"],
} as const;

export const RADIUS = {
  control: "4px",
  panel: "8px",
} as const;

export const SHADOW = {
  panel: "0 5px 14px rgb(0 0 0 / 24%)",
  menu: "0 8px 20px rgb(0 0 0 / 55%)",
} as const;

export const FONT = {
  sans: '-apple-system,BlinkMacSystemFont,"SF Pro Text","Helvetica Neue",Arial,sans-serif',
  mono: '"SF Mono",Menlo,Monaco,Consolas,monospace',
} as const;
