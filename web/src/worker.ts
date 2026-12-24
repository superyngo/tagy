// The service worker: keeps one whole build on the device, so that the page opens without a network.
//
// The page is asked from the network first, so an old build is never shown while the network works.
// The other files have names made from their content, so a kept one is always the right one.

/** Put here by build.ts: the files that the page needs besides itself, and a name for all of their content. */
declare const FILES: string[];
declare const CORE: string;
declare const BUILD_ID: string;

// Not in TypeScript's declarations for a page.
interface Extendable extends Event {
  waitUntil(task: Promise<unknown>): void;
}
interface Fetching extends Extendable {
  request: Request;
  respondWith(response: Promise<Response>): void;
}
interface Worker {
  registration: { scope: string };
  skipWaiting(): Promise<void>;
  addEventListener(type: "install" | "activate", listener: (event: Extendable) => void): void;
  addEventListener(type: "fetch", listener: (event: Fetching) => void): void;
}
const worker = globalThis as unknown as Worker;

const PREFIX = "tagy-";
const NAME = PREFIX + BUILD_ID;
const PAGE = "./";
/** Milliseconds until the kept page is shown instead. */
const PATIENCE = 3000;

/** All files or nothing. */
async function keep(): Promise<void> {
  const kept: [string, Response][] = [];
  // Read one by one: Chrome waits forever when it has several answers that nobody reads yet.
  for (const name of [PAGE, ...FILES]) {
    const response = await fetch(name, { cache: "no-cache" });
    if (!response.ok) throw new Error(`${name}: ${response.status}`);
    await response.clone().arrayBuffer();
    kept.push([name, response]);
  }
  // The server may have changed to another build in between.
  const page = await kept[0][1].clone().text();
  if (!FILES.every((name) => page.includes(name) || name === CORE)) throw new Error("the page is of another build");
  const cache = await caches.open(NAME);
  await Promise.all(kept.map(([name, response]) => cache.put(name, response)));
}

async function removeOlder(): Promise<void> {
  const names = await caches.keys();
  await Promise.all(
    names.filter((name) => name.startsWith(PREFIX) && name !== NAME).map((name) => caches.delete(name)),
  );
}

async function page(request: Request): Promise<Response> {
  const kept = await (await caches.open(NAME)).match(PAGE);
  if (!kept) return await fetch(request);
  try {
    const response = await fetch(request, { signal: AbortSignal.timeout(PATIENCE) });
    // All of it has to come in time. A server in trouble is like none.
    await response.clone().arrayBuffer();
    return response.status < 500 ? response : kept;
  } catch {
    return kept;
  }
}

async function file(request: Request): Promise<Response> {
  return await (await caches.open(NAME)).match(request) ?? await fetch(request);
}

worker.addEventListener("install", (event) => event.waitUntil(keep().then(() => worker.skipWaiting())));
worker.addEventListener("activate", (event) => event.waitUntil(removeOlder()));
worker.addEventListener("fetch", (event) => {
  const { request } = event;
  const { scope } = worker.registration;
  const url = request.url.split(/[?#]/)[0];
  if (request.mode === "navigate" && url === scope) event.respondWith(page(request));
  else if (request.method === "GET" && FILES.some((name) => url === scope + name)) event.respondWith(file(request));
});
