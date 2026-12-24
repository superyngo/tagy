// The only way to build the page: the core, the script and the styles, into dist/.
// Run with: deno task build

import { build, stop } from "esbuild";
import { compile } from "tailwindcss";
import { tokens } from "../design/system/tokens.ts";

const here = (path: string) => new URL(path, import.meta.url);
const read = (specifier: string) => Deno.readTextFile(new URL(import.meta.resolve(specifier)));
const dist = here("./dist/");
await Deno.mkdir(dist, { recursive: true });

const pack = await new Deno.Command("wasm-pack", {
  args: ["build", here("../crates/tagy-ffi").pathname, "--target", "web", "--profile", "wasm", "--no-opt", "--no-pack"],
  stdout: "inherit",
  stderr: "inherit",
}).output();
if (!pack.success) Deno.exit(1);

await build({
  entryPoints: [here("./src/app.ts").pathname],
  outfile: new URL("app.js", dist).pathname,
  bundle: true,
  format: "esm",
  target: "es2022",
  minify: true,
  sourcemap: true,
});
await stop();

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
await Deno.writeTextFile(new URL("app.css", dist), styles.build([...words]));

await Deno.copyFile(here("./index.html"), new URL("index.html", dist));
await Deno.copyFile(here("../crates/tagy-ffi/pkg/tagy_ffi_bg.wasm"), new URL("tagy_ffi_bg.wasm", dist));
