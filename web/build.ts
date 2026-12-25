// The only way to build the page: the core, the script and the styles, into dist/.
// Run with: deno task build
//
// A file that the page asks for has a name made from its content, so files of two builds never mix.

import { build, stop } from "esbuild";
import { compile } from "tailwindcss";
import { AppIcon } from "../design/system/components/icon.tsx";
import { COLOR } from "../design/system/theme.ts";
import { tokens } from "../design/system/tokens.ts";

const here = (path: string) => new URL(path, import.meta.url);
const read = (specifier: string) => Deno.readTextFile(new URL(import.meta.resolve(specifier)));
const dist = here("./dist/");
await Deno.mkdir(dist, { recursive: true });

/** The files of this build. */
const files = new Set<string>();
async function write(name: string, content: string | Uint8Array<ArrayBuffer>): Promise<void> {
  await Deno.writeFile(new URL(name, dist), typeof content === "string" ? new TextEncoder().encode(content) : content);
  files.add(name);
}
async function sha256(content: string | Uint8Array<ArrayBuffer>): Promise<Uint8Array<ArrayBuffer>> {
  const bytes = typeof content === "string" ? new TextEncoder().encode(content) : content;
  return new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
}
const named = async (name: string, content: string | Uint8Array<ArrayBuffer>, extension: string) =>
  `${name}-${(await sha256(content)).toHex().slice(0, 8)}.${extension}`;

function git(...args: string[]): string {
  const output = new Deno.Command("git", { args, cwd: here("./").pathname }).outputSync();
  if (!output.success) throw new Error(new TextDecoder().decode(output.stderr));
  return new TextDecoder().decode(output.stdout).trim();
}

const pack = await new Deno.Command("wasm-pack", {
  args: ["build", here("../crates/tagy-ffi").pathname, "--target", "web", "--profile", "wasm", "--no-opt", "--no-pack"],
  stdout: "inherit",
  stderr: "inherit",
}).output();
if (!pack.success) Deno.exit(1);

const wasm = await Deno.readFile(here("../crates/tagy-ffi/pkg/tagy_ffi_bg.wasm"));
const core = await named("tagy_ffi", wasm, "wasm");
await write(core, wasm);
const { htmlFiles, initSync, markdownFiles, xmlFiles } = await import("../crates/tagy-ffi/pkg/tagy_ffi.js");
initSync({ module: wasm });
const opened = { "application/xml": xmlFiles(), "text/html": htmlFiles(), "text/markdown": markdownFiles() };

// `+` when there are changes after that commit.
const commit = git("describe", "--always", "--exclude=*", "--abbrev=7", "--dirty=+");
const { outputFiles } = await build({
  entryPoints: [here("./src/app.ts").pathname],
  outdir: dist.pathname,
  entryNames: "[name]-[hash]",
  define: {
    CORE: JSON.stringify(core),
    FILES: JSON.stringify(opened),
    BUILD: JSON.stringify(`${git("log", "-1", "--format=%cs")} · ${commit}`),
  },
  write: false,
  bundle: true,
  format: "esm",
  target: "es2022",
  minify: true,
  sourcemap: true,
});
let script = "";
for (const { path, contents } of outputFiles) {
  const name = path.split(/[\\/]/).at(-1)!;
  if (name.endsWith(".js")) script = name;
  await write(name, new Uint8Array(contents));
}

// Every word of the sources: Tailwind ignores those that are not a class.
const sources = [here("./index.html")];
for (const entry of Deno.readDirSync(here("./src/"))) sources.push(here(`./src/${entry.name}`));
const words = new Set<string>();
for (const source of sources) {
  for (const word of (await Deno.readTextFile(source)).split(/[\s"'`<>=]+/)) words.add(word);
}
const styles = await compile(`
@layer theme, base, components, utilities;
@layer theme { ${await read("tailwindcss/theme.css")} }
@layer base { ${await read("tailwindcss/preflight.css")} }
@theme { ${tokens} }
${await read("../design/system/styles.css")}
@tailwind utilities;
`);
const css = styles.build([...words]);
const style = await named("app", css, "css");
await write(style, css);

const drawn = AppIcon({ size: 512 }).html.replace("<svg", '<svg xmlns="http://www.w3.org/2000/svg"');
const icon = await named("icon", drawn, "svg");
await write(icon, drawn);

async function image(name: string): Promise<string> {
  const content = await Deno.readFile(here(`./icons/${name}.png`));
  const to = await named(name, content, "png");
  await write(to, content);
  return to;
}
const manifest = JSON.stringify({
  id: "./",
  name: "tagy",
  description: "A tree editor for XML, HTML and Markdown files.",
  start_url: "./",
  scope: "./",
  display: "standalone",
  background_color: COLOR.panel,
  theme_color: COLOR.surface,
  icons: [
    { src: await image("icon-192"), sizes: "192x192", type: "image/png" },
    { src: await image("icon-512"), sizes: "512x512", type: "image/png" },
    { src: await image("icon-maskable-512"), sizes: "512x512", type: "image/png", purpose: "maskable" },
  ],
  // Each file from the file manager in its own window: none takes the place of an open one.
  file_handlers: [{ action: "./", accept: opened, launch_type: "multiple-clients" }],
  launch_handler: { client_mode: "navigate-new" },
});
await write("manifest.webmanifest", manifest);

let page = await Deno.readTextFile(here("./index.html"));
const names = { "app.css": style, "app.js": script, "icon.svg": icon, "icon-apple.png": await image("icon-apple-180") };
for (const [from, to] of Object.entries(names)) {
  if (page.split(`"${from}"`).length !== 2) throw new Error(`index.html must name ${from} once`);
  page = page.replace(`"${from}"`, `"${to}"`);
}
await write("index.html", page);

// The browser lets the page reach nothing but its own files. The one script inside index.html is allowed
// by its content; CodeMirror adds styles while it runs.
const inline = [...page.matchAll(/<script>(.*?)<\/script>/gs)];
if (inline.length !== 1) throw new Error("index.html must have one script inside");
const policy = [
  "default-src 'none'",
  `script-src 'self' 'wasm-unsafe-eval' 'sha256-${(await sha256(inline[0][1])).toBase64()}'`,
  "style-src 'self' 'unsafe-inline'",
  "connect-src 'self'",
  "img-src 'self'",
  "manifest-src 'self'",
  "worker-src 'self'",
  "base-uri 'none'",
  "form-action 'none'",
  "frame-ancestors 'none'",
].join("; ");
// In the form that Cloudflare reads; serve.ts sends the part for all files. Cloudflare may not change the page,
// or it adds a script of its own. That also turns off compression, so the other files do not say it.
await write(
  "_headers",
  `/*
  Content-Security-Policy: ${policy}
  X-Content-Type-Options: nosniff
  Referrer-Policy: no-referrer
/
  Cache-Control: public, max-age=0, must-revalidate, no-transform
`,
);

// The worker of a new build is a new file, whatever changed in it.
const id =
  (await sha256([page, script, style, core, icon, await Deno.readTextFile(new URL("_headers", dist))].join("\n")))
    .toHex().slice(0, 8);
await build({
  entryPoints: [here("./src/worker.ts").pathname],
  outfile: new URL("sw.js", dist).pathname,
  define: {
    FILES: JSON.stringify([script, style, core, icon]),
    CORE: JSON.stringify(core),
    BUILD_ID: JSON.stringify(id),
  },
  bundle: true,
  target: "es2022",
  minify: true,
});
files.add("sw.js");
await stop();

// Last, so that a server of dist/ always has a whole build.
for (const { name } of [...Deno.readDirSync(dist)]) if (!files.has(name)) await Deno.remove(new URL(name, dist));
