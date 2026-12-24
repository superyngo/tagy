// theme.ts as declarations for Tailwind's @theme.

import { COLOR, FONT, RADIUS, SHADOW, TEXT } from "./theme.ts";

const kebab = (name: string) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
export const tokens = [
  ...Object.entries(COLOR).map(([name, value]) => `--color-${kebab(name)}:${value};`),
  ...Object.entries(TEXT).map(([name, [size, lineHeight]]) =>
    `--text-${kebab(name)}:${size};--text-${kebab(name)}--line-height:${lineHeight};`
  ),
  ...Object.entries(RADIUS).map(([name, value]) => `--radius-${kebab(name)}:${value};`),
  ...Object.entries(SHADOW).map(([name, value]) => `--shadow-${kebab(name)}:${value};`),
  ...Object.entries(FONT).map(([name, value]) => `--font-${kebab(name)}:${value};`),
].join("\n");
