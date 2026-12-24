# web 2: a public address, an installed app, and working offline

Status: Done 2026-12-24

**Goal:** tagy has a public address that works without the owner's computer, can be installed like a
program, and opens and edits files with no network (BACKLOG O53).

**Source of truth:** [ADR 0001](../adr/0001-tagy-architecture.md); rules in
[ui-guide.md](../reference/ui-guide.md); `ui.pwa-baseline`, `ui.about-panel` and `ui.start-failure` of
`wens-dev-principles`; "Web" in `packaging-release.md` of `rust-crossplatform-app`.

**Terminology:** no new entry.

**Not in this plan:** the desktop app (O32), phones and touch, releases with version numbers, a notice in
an open page that a newer build exists, statistics about visitors, highlighting the syntax.

## What there is now

- The page is five files in `web/dist/`, made by `web/build.ts`, all addresses relative. Any host of
  plain files can serve it. Without the source map it is about 270 KB to download, compressed.
- `web/serve.ts` on the owner's computer is the only server.
- No manifest, no service worker, no icon. All crates have version `0.0.0`.
- The owner's `confy` is at `confy.turkeyang.net`: Cloudflare builds it at every push to `main` and serves
  the files. Its script and its core always have the same names, and its service worker asks the network
  for each of them.

## Behavior

1. **The address** is `https://tagy.turkeyang.net/`. Anyone can open it.
2. **Files stay on the device.** The page already sends nothing. Now the browser enforces it: the page's
   security policy forbids a connection to any other server.
3. **Offline.** After the first visit, the page opens and does everything without a network.
4. **Never an old build when the network works.** The page itself is asked from the network each time it
   is opened. Without an answer in 3 seconds the kept one opens. On a very slow network that can be the
   build before; the next opening gets the new one.
5. **Never half of each build.** The script, the styles and the core have a name made from their content,
   and the page names the ones it needs. A new build is kept only when all of its files have arrived.
6. **Never a reload unasked.** A page that is open stays as it is, with its changes, when a new build comes.
7. **Installed** in Chrome and Edge from the address bar, in Safari with "Add to Dock": an own window and an
   own icon. The page itself does not ask to be installed.
8. **Opened from the file manager.** In Chrome and Edge on a computer, an installed tagy is offered under
   "Open With" for `.xml`. Each file gets its own window, so no open file is replaced. Saving writes that
   file, after the browser asks. Safari and Firefox do not have this.
9. **Which build is this?** The bottom of the **Keys** window says the commit and its date, with a link to
   the source code, in both languages.

## How

**Names.** `build.ts` empties `dist/`, builds, and writes `app-<hash>.js`, `app-<hash>.css` and
`tagy_ffi-<hash>.wasm`, then an `index.html` with these names. There is one build for the owner's computer,
the tests and the public address.

**Service worker.** `web/src/worker.ts`, built to `sw.js` with the list of files and their common hash:

| Event | What it does |
|---|---|
| install | gets all files into a new cache named by the hash; if one fails, nothing is kept |
| activate | removes the older caches |
| the page is asked for | network, up to 3 seconds; then the kept page |
| a file of the build | from the cache, else the network |
| anything else | not touched |

It is registered on every secure address, also by `deno task dev`: what is tested is what is published. A
browser that refuses it, as some private windows do, runs the page without offline.

**Headers.** One list in `build.ts`: the security policy, `nosniff`, no referrer, no framing. The build
writes it to `dist/_headers` for Cloudflare, and `serve.ts` reads that file and sends the same, so the tests run under it.
CodeMirror adds its styles to the page while it runs, so inline styles stay allowed; scripts do not, except the
one in `index.html`, by its hash.

**Opening from the file manager.** `file_handlers` in the manifest, and `launchQueue` in `files.ts`, which
gives the same `PickedFile` as **Open**. Everything after it exists.

**Publishing.** `wrangler.toml` (files only, no code on the server, the address, no second address under
`workers.dev`) and `web/cf-build.sh`, which installs Rust, `wasm-pack` and Deno at fixed versions, builds, and
runs the tests that need no browser. If one fails, the old build stays online. The tests in Chrome and Firefox run
on the owner's computer before a push, as now.

## Tasks

- [x] **1. Icon and the line in the Keys window, drawn.** Three icons on a new design page, each at 16, 32,
      180 and 512 pixels, on a dark and a light background and cut to a circle; the build line on page `10`.
      Verify: `deno task build` in `design/`, screenshots. **The owner chooses before any web code.**
      Drawn 2026-12-24 on page `11` and page `10`. The owner chose the letter in a tag, `<t>`.
- [x] **2. Names, headers, build line.** `build.ts`, `serve.ts`, `index.html`, `dialog.ts`,
      `strings.ts`. Verify: all web tests pass under the policy; new tests: a request to another server is
      refused, and the build line shows the commit in both languages. The icon of the browser tab came with this
      task: the policy refuses the empty one that was there.
- [x] **3. Offline and installed.** `worker.ts`, the manifest, the icons, `files.ts`. Verify, in Chrome and
      Firefox: with the server stopped, the page opens, edits and saves; a new build is there at the next opening;
      a build with one file missing is not kept; with a server that does not answer, the kept page opens; a new build
      leaves an open page with changes alone. In Chrome: no complaint about the manifest; a file given by a
      stand-in `launchQueue` opens and is written.
- [x] **4. Public.** `wrangler.toml`, `web/cf-build.sh`; run the script once in a clean Linux container, if
      there is one on this computer. Then the owner does the steps below. Verify at the public address: the
      headers, the build line, offline, and that the files are those of the commit.
      *2026-12-24: the files are written. The script ran in a clean x86_64 Ubuntu 24.04 container: build and the 11
      tests that need no browser passed, no `+` in the build line. Its output, served by `wrangler dev`, had the
      headers and opened in Chrome with the server stopped. The owner then
      asked the agent to do the dashboard's steps, done with `cf`: a first upload by hand to create the Worker, then
      the repository connected with the settings below, on the account's one build token ("confy build token").
      Cloudflare's own build passed. At the public address: the headers, the build line `cf896f3`, the script and page
      the same as a local build, nothing against installing, and the example opened offline in Chrome.
      Found and closed the same day: O56, O57, O58.*
- [x] **5. Finish.** The owner installs it, opens a file from Finder and saves it; `README.md`,
      `ARCHITECTURE.md`, `development.md`, `ui-guide.md`; close O53.
      *2026-12-24: done. The owner installed it, opened files from Finder, saved, and used it without a network.*

Each task ends with its changelog entry, its docs and one commit.

## What only the owner can do (task 4)

In the Cloudflare dashboard, once, after the push of task 4:

1. **Workers & Pages** > create > import the repository `superyngo/tagy`; name `tagy`, branch `main`.
2. Build command `bash web/cf-build.sh`, deploy command `npx wrangler deploy`.
3. In the build settings, exclude `docs/*` and `design/pages/*` from what starts a build.

`wrangler.toml` asks for the address, and Cloudflare makes its DNS record and certificate. If that is refused,
it is added by hand under **Domains & Routes**. From then on **each push to `main` is public**.
Going back is one click on an older deployment.

## Risks

- **A wrong service worker stays in browsers.** The browser asks for `sw.js` itself on the network, never
  from the worker's cache, so a corrected one replaces it. The tests of task 3 run before anything is public.
- **The policy blocks something that is needed.** All browser tests run under it.
- **A deployment while a page is loading** can take away a file it needs. Then the message with
  **Reload** appears, which exists already.
- **Settings are kept per address.** The language and the width of the **Detail panel** are chosen again on
  the new one.
- **The build at Cloudflare is untested until the first push.** Their machine has no Rust and no Deno;
  the container check finds most of what can fail.

## Questions for the owner

Answered 2026-12-24: all three as recommended.

1. **Is `tagy.turkeyang.net` right?** **Recommended: yes**, beside `confy`. The other answer is
   `superyngo.github.io/tagy`: no Cloudflare setup, but it cannot send the headers, so the policy would have
   to move into the page and lose its rule against framing.
2. **Publish at every push to `main`?** **Recommended: yes**, as `confy` does. Nothing is pushed without your
   word already. The other answer is a command run by hand on this computer: a second step to forget, but a
   push alone changes nothing.
3. **Include "Open With" for `.xml`?** **Recommended: yes.** It is little code, and it is what makes the
   installed tagy feel like a program. Chrome asks for permission the first time.
