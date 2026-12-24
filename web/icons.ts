// Draws the icons that must be pixels, into icons/. They are in the repository, because the build has no browser.
// Run with: deno task icons, after the icon has changed.

import { AppIcon, type IconShape } from "../design/system/components/icon.tsx";
import { launch } from "./tests/browsers.ts";

const ICONS: [string, number, IconShape][] = [
  ["icon-192", 192, "rounded"],
  ["icon-512", 512, "rounded"],
  ["icon-maskable-512", 512, "square"],
  ["icon-apple-180", 180, "square"],
];

const browser = await launch("chrome", Deno.makeTempDirSync());
const page = await browser.newPage();
for (const [name, size, shape] of ICONS) {
  await page.setViewport({ width: size, height: size });
  await page.setContent(
    `<body style="margin:0">${AppIcon({ size, shape }).html.replace("<svg", '<svg style="display:block"')}`,
  );
  const image = await page.screenshot({ omitBackground: true });
  await Deno.writeFile(new URL(`./icons/${name}.png`, import.meta.url), image);
}
await browser.close();
