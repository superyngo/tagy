// Serves dist/, as built last. Run with: deno task dev
//
// On all interfaces, so that other devices reach it, also through a proxy: every address in the
// page is relative, and no name of a host is asked for.

export const PORT = 3380;

const TYPES: Record<string, string> = {
  html: "text/html; charset=utf-8",
  js: "text/javascript; charset=utf-8",
  css: "text/css; charset=utf-8",
  map: "application/json",
  svg: "image/svg+xml",
  png: "image/png",
  webmanifest: "application/manifest+json",
  wasm: "application/wasm",
};
const DIST = new URL("./dist/", import.meta.url);

/** Those that build.ts wrote for all files. */
async function headers(dist: URL): Promise<[string, string][]> {
  const lines = (await Deno.readTextFile(new URL("_headers", dist))).split(/\n(?=\S)/)[0].split("\n").slice(1);
  return lines.map((line) => [line.slice(0, line.indexOf(":")).trim(), line.slice(line.indexOf(":") + 1).trim()]);
}

/** `dist`: another build than the last one, for a test. */
export function serve(port: number, hostname: string, dist = DIST): Deno.HttpServer<Deno.NetAddr> {
  return Deno.serve({ port, hostname, onListen: () => {} }, async (request) => {
    const name = new URL(request.url).pathname.slice(1) || "index.html";
    const type = TYPES[name.split(".").at(-1)!];
    // Only the files of dist/ itself.
    if (!type || !/^[\w.-]+$/.test(name)) return new Response("not found", { status: 404 });
    try {
      const body = await Deno.readFile(new URL(name, dist));
      return new Response(body, {
        headers: [...await headers(dist), ["content-type", type], ["cache-control", "no-store"]],
      });
    } catch {
      return new Response("not found", { status: 404 });
    }
  });
}

if (import.meta.main) {
  serve(PORT, "0.0.0.0");
  console.log(`http://localhost:${PORT}/`);
}
