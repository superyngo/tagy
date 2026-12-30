// The built page in the installed Chrome and Firefox, with real keys and clicks.

import assert from "node:assert/strict";
import type { Browser, ElementHandle, HTTPRequest, Page } from "puppeteer-core";
import { serve } from "../serve.ts";
import { BROWSERS, launch, type Name } from "./browsers.ts";

const server = serve(0, "127.0.0.1");
const url = `http://127.0.0.1:${server.addr.port}/`;
const folder = await Deno.makeTempDir({ prefix: "tagy-web-test-" });
const downloads = `${folder}/downloads`;
await Deno.mkdir(downloads);

const encode = (text: string) => new TextEncoder().encode(text);
async function onDisk(name: string, content: string | Uint8Array): Promise<string> {
  const path = `${folder}/${name}`;
  await Deno.writeFile(path, typeof content === "string" ? encode(content) : content);
  return path;
}

/** What went wrong in a page, unless the test wanted it. */
const errors: unknown[] = [];

async function visit(browser: Browser, fails = false): Promise<Page> {
  const page = await browser.newPage();
  if (!fails) page.on("pageerror", (error) => errors.push(error));
  await page.goto(url);
  await page.waitForSelector("text/Try an example");
  return page;
}

/** As a browser that was never here: else what is kept on the device is used. */
const forget = (page: Page) =>
  page.evaluate(async () => {
    for (const each of await navigator.serviceWorker.getRegistrations()) await each.unregister();
    for (const name of await caches.keys()) await caches.delete(name);
  });

const waitStatus = (page: Page, text: string) =>
  page.waitForFunction(
    (text) => document.querySelector("[role=status]")?.textContent?.includes(text),
    { timeout: 20_000 },
    text,
  );
/** Longer than what the page waits for before a check. */
const waitRest = () => new Promise((resolve) => setTimeout(resolve, 600));
/** The rows in the window, `*` before the selected one. */
const rows = (page: Page) =>
  page.$eval("[role=tree]", (tree) => {
    const { top, bottom } = tree.getBoundingClientRect();
    return [...tree.querySelectorAll("[role=treeitem]")].filter((row) => {
      const box = row.getBoundingClientRect();
      return box.top >= top - 1 && box.bottom <= bottom + 1;
    }).map((row) => (row.getAttribute("aria-selected") === "true" ? "*" : "") + row.textContent);
  });
const selected = async (page: Page) => (await rows(page)).find((row) => row.startsWith("*"))?.slice(1);
const text = (page: Page, selector: string) => page.$eval(selector, (element) => element.textContent);
const isOff = (page: Page, label: string) =>
  page.$eval(`xpath/.//header/button[.="${label}"]`, (button) => button.getAttribute("aria-disabled") === "true");
const click = (page: Page, label: string) => page.locator(`xpath/.//button[.="${label}"]`).click();
async function press(page: Page, ...keys: string[]): Promise<void> {
  for (const key of keys) await page.keyboard.press(key as "Enter");
}
async function chord(page: Page, modifier: "Control" | "Shift" | "Meta" | "Alt", key: string): Promise<void> {
  await page.keyboard.down(modifier);
  await page.keyboard.press(key as "Enter");
  await page.keyboard.up(modifier);
}
async function clickRow(page: Page, label: string, count = 1): Promise<void> {
  const row = await page.$(`xpath/.//*[@role="treeitem"][contains(., '${label}')]`);
  assert(row, `no row ${label}`);
  const box = (await row.boundingBox())!;
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { count });
}

/** By the browser's own field for files, as in a browser without handles. */
async function open(page: Page, path: string): Promise<void> {
  await page.evaluate(() => {
    // deno-lint-ignore no-explicit-any
    const scope = globalThis as any;
    delete scope.showOpenFilePicker;
    delete scope.showSaveFilePicker;
    HTMLInputElement.prototype.click = function () {
      scope.picked = this;
    };
  });
  await chord(page, "Control", "o");
  const input = await page.waitForFunction(() => (globalThis as unknown as { picked: HTMLInputElement }).picked);
  await (input as ElementHandle<HTMLInputElement>).uploadFile(path);
  await page.evaluate(() => delete (globalThis as { picked?: unknown }).picked);
}

/** The text of the file as it would be saved. */
async function saved(page: Page, name: string): Promise<string> {
  await chord(page, "Control", "s");
  const bytes = await downloaded(name);
  // The first time it says that this is a copy.
  await page.waitForFunction(() =>
    document.querySelector("dialog") || document.querySelector("[role=status]")!.textContent!.includes("saved")
  );
  if (await page.$("dialog")) await click(page, "OK");
  return new TextDecoder().decode(bytes);
}
const type = async (page: Page, text: string) => {
  await page.waitForFunction(() => document.activeElement?.matches("textarea"));
  await page.keyboard.type(text);
};
/** In place of what is in the field. */
const retype = async (page: Page, text: string) => {
  await page.$eval("textarea", (area) => area.select());
  await type(page, text);
};
const choose = (page: Page, label: string) =>
  page.locator(`xpath/.//*[@role="menuitem"][starts-with(., "${label}")]`).click();
const part = (page: Page, name: string) => page.waitForSelector(`[data-part="${name}"]`);
async function dots(row: ElementHandle<Element>): Promise<void> {
  await row.hover();
  await (await row.$("[data-menu]"))!.click();
}
const selectedRow = async (page: Page) => (await page.$("[role=tree] [aria-selected=true]"))!;

/** The text that is seen, `|` at the caret. */
const rawText = (page: Page) =>
  page.evaluate(() => {
    const lines = [...document.querySelectorAll(".cm-line")];
    const { focusNode, focusOffset } = getSelection()!;
    return lines.map((line) => {
      if (!line.contains(focusNode)) return line.textContent;
      const before = document.createRange();
      before.setStart(line, 0);
      before.setEnd(focusNode!, focusOffset);
      const at = before.toString().length;
      return `${line.textContent!.slice(0, at)}|${line.textContent!.slice(at)}`;
    }).join("\n");
  });
/** Each part that has a color of its own, after the name of that color. */
const colors = (page: Page, selector: string) =>
  page.$$eval(`${selector} span, ${selector} mark`, (parts) =>
    parts.flatMap((part) => {
      const color = /text-(?:syntax-)?(tag|name|value|muted italic|muted|accent)/.exec(part.className)?.[1];
      return color && !part.children.length && part.textContent ? [`${color} ${part.textContent}`] : [];
    }));
const COMMAND = "Meta";

async function downloaded(name: string): Promise<Uint8Array> {
  for (let i = 0; i < 100; i++) {
    try {
      const bytes = await Deno.readFile(`${downloads}/${name}`);
      const parts = [...Deno.readDirSync(downloads)].filter(({ name }) => /part$|crdownload$/.test(name));
      if (bytes.length > 0 && parts.length === 0) {
        await Deno.rename(`${downloads}/${name}`, `${folder}/taken-${crypto.randomUUID()}`);
        return bytes;
      }
    } catch {
      // Not there yet.
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  throw new Error(`${name} was not downloaded`);
}

for (const name of Object.keys(BROWSERS) as Name[]) {
  Deno.test(name, { sanitizeResources: false, sanitizeOps: false }, async (t) => {
    const browser = await launch(name, downloads);
    try {
      await t.step("the example, by mouse", async () => {
        const page = await visit(browser);
        await click(page, "Try an example");
        await waitStatus(page, "opened example.xml");
        assert.deepEqual(await rows(page), [
          '*<?xml version="1.0" encoding="UTF-8"?>',
          "<!-- a small example -->",
          "▾<catalog>",
          '▾<book id="b1" lang="en">',
          "▸<title>",
          '▸<price currency="USD">',
          "<empty>",
          "▸<notes>",
          '▾<book id="b2" lang="zh">',
          "▸<title>",
          '▸<price currency="TWD">',
        ]);
        await clickRow(page, "b1");
        assert.equal(await text(page, "nav"), "catalog›book");
        assert.equal(await text(page, "[role=listbox]"), "tagbookidb1langen+ Attribute<!-- first print -->");
        await clickRow(page, "b1", 2);
        assert.equal((await rows(page)).length, 7);
        await new Promise((resolve) => setTimeout(resolve, 500));
        await clickRow(page, "b1", 2);
        assert.equal((await rows(page))[7], "▸<notes>");
        await (await page.$('xpath/.//*[@role="treeitem"][contains(., "notes")]//*[@data-fold]'))!.click();
        assert.equal((await rows(page))[8], "CDATAraw <markup> inside");
        assert.equal(await selected(page), '▾<book id="b1" lang="en">');
        await click(page, "catalog");
        assert.equal(await selected(page), "▾<catalog>");
        // A press on a button leaves the keys to the tree.
        await click(page, "Hide comments");
        assert.equal((await rows(page))[1], "*▾<catalog>");
        await press(page, "ArrowDown");
        assert.equal(await selected(page), '▾<book id="b1" lang="en">');
        await page.close();
      });

      await t.step("on a phone the top row holds all, and some of the file's name", async () => {
        const page = await visit(browser);
        await page.setViewport({ width: 360, height: 640 });
        await page.waitForFunction(() => innerWidth === 360);
        await open(page, await onDisk("AndroidManifest.xml", "<catalog>\n  <book/>\n  <book/>\n</catalog>\n"));
        await waitStatus(page, "opened");
        await press(page, "ArrowDown", "d");
        await page.waitForFunction(() => !document.querySelector<HTMLElement>("header [role=img]")!.hidden);
        const fits = async (language: string) => {
          const [past, name] = await page.$eval("header", (header) => [
            [...header.children].filter((part) => part.getBoundingClientRect().right > innerWidth).length +
            header.scrollWidth - header.clientWidth,
            header.firstElementChild!.getBoundingClientRect().width,
          ]);
          assert.equal(past, 0, `${language}: past the edge`);
          assert(name > 60, `${language}: ${name} px of the name`);
        };
        await fits("English");
        // The choice is kept for the pages after this one, so it is put back.
        await press(page, "?");
        await click(page, "中文");
        await press(page, "Escape");
        await fits("中文");
        await press(page, "?");
        await click(page, "English");
        await page.close();
      });

      await t.step("keys, search and Filter", async () => {
        const page = await visit(browser);
        await click(page, "Try an example");
        await waitStatus(page, "opened");
        await press(page, "End", "ArrowRight", "ArrowRight");
        assert.equal(await selected(page), "300");
        await press(page, "ArrowLeft", "ArrowLeft");
        assert.equal(await selected(page), '▸<price currency="TWD">');
        await press(page, "ArrowLeft");
        assert.equal(await selected(page), '▾<book id="b2" lang="zh">');
        await press(page, "g", "/");
        await page.keyboard.type("price");
        assert.match((await text(page, "[role=search]"))!, /0\/2/);
        await press(page, "Enter");
        assert.equal(await selected(page), '▸<price currency="USD">');
        await press(page, "n");
        assert.equal(await selected(page), '▸<price currency="TWD">');
        await press(page, "N");
        assert.equal(await selected(page), '▸<price currency="USD">');
        await press(page, "f");
        assert.deepEqual(await rows(page), [
          "▾<catalog>",
          '▾<book id="b1" lang="en">',
          '*▸<price currency="USD">',
          '▾<book id="b2" lang="zh">',
          '▸<price currency="TWD">',
        ]);
        await press(page, "Escape");
        assert.equal(await page.$eval("input", (input) => input.value), "");
        assert.equal((await rows(page))[0], '<?xml version="1.0" encoding="UTF-8"?>');
        await press(page, "?");
        assert.match((await text(page, "dialog"))!, /next, previous match/);
        await press(page, "?");
        assert.equal(await page.$("dialog"), null);
        await press(page, "g");
        assert.match((await selected(page))!, /^<\?xml/);
        // The keyboard's place is seen.
        assert.equal(
          await page.$eval("[aria-selected=true]", (row) => getComputedStyle(row).outlineStyle),
          "solid",
        );
        await page.close();
      });

      await t.step("the whole tree, and one level", async () => {
        const page = await visit(browser);
        await click(page, "Try an example");
        await waitStatus(page, "opened");
        const count = async () => (await page.$$("[role=treeitem]")).length;
        const atFirst = await count();
        await page.locator("aria/Expand all (9)").click();
        assert(await count() > atFirst);
        assert(!(await rows(page)).some((row) => row.includes("▸")));
        // The keys go on in the tree, and the selection comes up into view.
        await press(page, "End");
        assert.equal(await selected(page), "300");
        await page.locator("aria/Collapse all (0)").click();
        assert.equal(await selected(page), "▸<catalog>");
        const closed = await rows(page);
        assert.deepEqual(closed.filter((row) => /[▸▾]/.test(row)), [
          "*▸<catalog>",
        ]);
        await press(page, "1", "1", "1", "End");
        assert.equal(await selected(page), "300");
        await press(page, "2");
        assert.equal(await selected(page), '▸<price currency="TWD">');
        await press(page, "2", "2");
        assert.deepEqual(await rows(page), closed);
        await press(page, "9");
        assert(!(await rows(page)).some((row) => row.includes("▸")));
        await press(page, "0");
        assert.deepEqual(await rows(page), closed);
        assert(await isOff(page, "Undo"));
        // Typed, they are text.
        await press(page, "/", "9", "0");
        assert.equal(await page.$eval("input", (input) => input.value), "90");
        await page.close();
      });

      await t.step("the Detail panel's border", async () => {
        const page = await visit(browser);
        await click(page, "Try an example");
        await waitStatus(page, "opened");
        const width = () => page.$eval("aside", (side) => side.offsetWidth);
        assert.equal(await width(), 288);
        const drag = async (to: number) => {
          const box = (await (await page.$("[role=separator]"))!.boundingBox())!;
          await page.mouse.move(box.x + 2, 300);
          await page.mouse.down();
          await page.mouse.move(to, 300, { steps: 4 });
          await page.mouse.up();
        };
        await drag(600);
        assert.equal(await width(), 400);
        await page.reload();
        await click(page, "Try an example");
        await waitStatus(page, "opened");
        assert.equal(await width(), 400);
        await drag(998);
        assert.equal(await width(), 6);
        await press(page, "i");
        assert.equal(await width(), 400);
        const box = (await (await page.$("[role=separator]"))!.boundingBox())!;
        await page.mouse.click(box.x + 2, 300, { count: 2 });
        assert.equal(await width(), 288);
        await page.setViewport({ width: 460, height: 440 });
        await page.waitForFunction(() => document.querySelector("aside")!.offsetWidth === 460);
        assert.equal(await page.$eval("body", (body) => body.scrollWidth), 460);
        await page.close();
      });

      const MIXED = "\ufeff<r>\n  <a>一😀</a>  \r\n  <b/>\t\r\n</r>\n";
      await t.step("untouched bytes, and a download", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("mixed.xml", MIXED));
        await waitStatus(page, "opened mixed.xml");
        assert(await isOff(page, "Save"));
        await chord(page, "Control", "s");
        assert.match((await text(page, "dialog"))!, /cannot write to the file/);
        await press(page, "Enter");
        await waitStatus(page, "saved as a download");
        assert.deepEqual(await downloaded("mixed.xml"), encode(MIXED));

        await clickRow(page, "<b>");
        await press(page, "d");
        assert(!await isOff(page, "Save"));
        assert.match(await page.title(), /^●/);
        await press(page, "z");
        assert(await isOff(page, "Save"));
        await press(page, "y");
        await click(page, "Save");
        // Told once for a file.
        await waitStatus(page, "saved as a download");
        assert(await isOff(page, "Save"));
        assert.deepEqual(await downloaded("mixed.xml"), encode(MIXED.replace("  <b/>\t\r\n", "")));
        await page.close();
      });

      const LINES = "<r>\n  <a x='1'/>\n  <b>t</b>\n  <!--c-->\n</r>\n";
      const edited = async (name: string, row: string, edit: (page: Page) => Promise<unknown>) => {
        const page = await visit(browser);
        await open(page, await onDisk(name, LINES));
        await waitStatus(page, "opened");
        await clickRow(page, row);
        await edit(page);
        assert.equal(await page.$("textarea"), null);
        const result = await saved(page, name);
        await page.close();
        return result;
      };
      const menu = (label: string) => async (page: Page) => {
        await dots(await selectedRow(page));
        await choose(page, label);
      };
      await t.step("each action on a Node, by key and by menu", async () => {
        const enter = (text: string) => async (page: Page) => {
          await type(page, text);
          await press(page, "Enter");
        };
        const actions: [string, string, string, string, ((page: Page) => Promise<unknown>)?][] = [
          ["<a", "a", "Insert…", LINES.replace("/>\n", "/>\n  <n/>\n"), enter("<n/>")],
          ["<b", "t", "Wrap", LINES.replace("<b>t</b>", "<w>\n    <b>t</b>\n  </w>"), enter("w")],
          ["<b", "T", "Unwrap", LINES.replace("<b>t</b>", "t")],
          ["<b", "r", "Turn into", LINES.replace("<b>t</b>", "<!--<b>t</b>-->")],
          ["<b", "K", "Move up", "<r>\n  <b>t</b>\n  <a x='1'/>\n  <!--c-->\n</r>\n"],
          ["<a", "J", "Move down", "<r>\n  <b>t</b>\n  <a x='1'/>\n  <!--c-->\n</r>\n"],
          ["<b", "X", "Cut", LINES.replace("  <b>t</b>\n", "")],
          ["<b", "d", "Delete", LINES.replace("  <b>t</b>\n", "")],
        ];
        for (const [row, key, label, expected, then] of actions) {
          const by = (start: (page: Page) => Promise<unknown>) => async (page: Page) => {
            await start(page);
            await then?.(page);
          };
          assert.equal(await edited("node.xml", row, by((page) => press(page, key))), expected, key);
          assert.equal(await edited("node.xml", row, by(menu(label))), expected, label);
        }
        const back = "<r><!--<b/>--></r>";
        const page = await visit(browser);
        await open(page, await onDisk("back.xml", back));
        await waitStatus(page, "opened");
        await clickRow(page, "<b/>");
        await menu("Turn back")(page);
        assert.equal(await saved(page, "back.xml"), "<r><b/></r>");
        // Refused: told below, nothing changed.
        await clickRow(page, "<r>");
        await menu("Delete")(page);
        await waitStatus(page, "only root Element");
        await page.close();
      });

      await t.step("Format, of the document and of the selected Nodes", async () => {
        const flat = "<r>\n  <a><b/></a>\n  <c><d/></c>\n  <e><f/></e>\n</r>\n";
        const a = flat.replace("<a><b/></a>", "<a>\n    <b/>\n  </a>");
        const two = a.replace("<c><d/></c>", "<c>\n    <d/>\n  </c>");
        const all = two.replace("<e><f/></e>", "<e>\n    <f/>\n  </e>");
        const path = await onDisk("flat.xml", flat);
        const several = (page: Page) => chord(page, "Shift", "ArrowDown");
        const ways: [string, string, (page: Page) => Promise<unknown>][] = [
          ["=", a, (page) => press(page, "=")],
          ["the menu", a, menu("Format")],
          ["= of two", two, async (page) => {
            await several(page);
            await press(page, "=");
          }],
          ["the menu of two", two, async (page) => {
            await several(page);
            await menu("Format")(page);
          }],
          ["F", all, (page) => press(page, "F")],
          ["F in the Detail panel", all, (page) => press(page, "Tab", "F")],
          ["the button", all, (page) => click(page, "Format")],
          ["the button, on a phone", all, async (page) => {
            await page.setViewport({ width: 360, height: 640 });
            await page.waitForFunction(() => innerWidth === 360);
            await click(page, "Format");
          }],
        ];
        for (const [way, expected, act] of ways) {
          const page = await visit(browser);
          await open(page, path);
          await waitStatus(page, "opened");
          await clickRow(page, "<a>");
          await act(page);
          await waitStatus(page, "formatted");
          assert.match((await rows(page)).filter((row) => row.startsWith("*")).join(), /<a>/, `${way}: the selection`);
          assert.equal(await saved(page, "flat.xml"), expected, way);
          await page.close();
        }

        const page = await visit(browser);
        await open(page, path);
        await waitStatus(page, "opened");
        await click(page, "Format");
        await waitStatus(page, "formatted");
        // Nothing more to do is no refusal, and no step to undo.
        await click(page, "Format");
        await waitStatus(page, "nothing to format");
        assert.equal(await text(page, "[role=status]"), "nothing to format");
        await click(page, "Undo");
        assert(await isOff(page, "Undo"));
        assert(await isOff(page, "Save"));
        // What is typed is kept first, and then one step each.
        await clickRow(page, "<a>");
        await press(page, "Enter");
        await retype(page, "x");
        await click(page, "Format");
        await waitStatus(page, "formatted");
        assert.equal(await saved(page, "flat.xml"), all.replace("<a>", "<x>").replace("</a>", "</x>"));
        // Typed, both are letters.
        await press(page, "Enter");
        await retype(page, "F=");
        assert.equal(await page.$eval("textarea", (area) => area.value), "F=");
        await press(page, "Escape");
        await page.close();
      });

      await t.step("Problems: the marks, the number and the list", async () => {
        const twice = '<r>\n  <g>\n    <a id="x"/>\n  </g>\n  <b id="x"/>\n  <c id="y"/>\n</r>\n';
        const page = await visit(browser);
        const count = () =>
          page.$eval("button[aria-expanded]", (button) => button.checkVisibility() && button.textContent);
        const waitCount = (text: string | false) =>
          page.waitForFunction(
            (text) => {
              const button = document.querySelector("button[aria-expanded]")!;
              return (button.checkVisibility() && button.textContent) === text;
            },
            {},
            text,
          );
        const list = () =>
          page.$eval(
            "[data-problems]",
            (list) =>
              list.checkVisibility() && [...list.querySelectorAll("[role=option]")].map((entry) =>
                (entry.getAttribute("aria-selected") === "true" ? "*" : "") + entry.textContent
              ),
          );
        const [one, two] = ["▲the ID 'x' is not unique (1 of 2)", "▲the ID 'x' is not unique (2 of 2)"];
        const isIn = (selector: string) => page.$eval(selector, (element) => element === document.activeElement);

        await open(page, await onDisk("twice.xml", twice));
        await waitStatus(page, "opened twice.xml");
        // By itself, a moment after it was opened; the list does not open.
        await waitCount("▲2");
        assert.equal(await list(), false);
        assert(await isOff(page, "Undo") && await isOff(page, "Save"));
        await press(page, "0");
        assert.deepEqual(await rows(page), ["*▸▲<r>"]);
        await press(page, "1");
        assert.deepEqual(await rows(page), ["*▾<r>", "▸▲<g>", '▲<b id="x">', '<c id="y">']);

        await press(page, "p");
        assert.deepEqual(await list(), [`*${one}`, two]);
        assert.equal(await selected(page), '▲<a id="x">', "what is closed around it opens");
        await press(page, "ArrowDown", "ArrowDown");
        assert.deepEqual(await list(), [one, `*${two}`]);
        assert.equal(await selected(page), '▲<b id="x">');
        // The tree and the list go together, both ways.
        await press(page, "Enter");
        assert(await isIn("[role=tree]"));
        await press(page, "ArrowUp");
        assert.deepEqual(await list(), [`*${one}`, two]);
        await press(page, "ArrowDown", "ArrowDown");
        assert.deepEqual(await list(), [one, two]);
        await press(page, "p", "Tab");
        assert(await isIn("[role=tree]"));
        await press(page, "p", "Escape");
        assert.equal(await list(), false);
        assert(await isIn("[role=tree]"));

        await page.locator("button[aria-expanded]").click();
        await page.locator("[data-problem='1']").click();
        assert.equal(await selected(page), '▲<b id="x">');
        // A hidden Node is shown.
        await press(page, "/");
        await page.keyboard.type("y");
        await press(page, "Enter", "f");
        await page.locator("[data-problem='0']").click();
        assert.equal(await selected(page), '▲<a id="x">');
        await press(page, "Enter", "Escape");
        // The list is of the tree.
        await press(page, "x");
        assert.equal(await list(), false);
        assert.equal(await count(), false);
        await press(page, "Escape");
        assert.deepEqual(await list(), [`*${one}`, two]);
        await page.locator("aria/Close the list (esc)").click();
        assert.equal(await list(), false);

        // Changed, and asked for at once: the check comes first.
        await press(page, "p", "Enter", "d", "p");
        await waitStatus(page, "no Problems");
        assert.equal(await list(), false);
        assert.equal(await count(), false);
        await press(page, "z");
        await waitCount("▲2");
        // The last one goes, and the list with it.
        await press(page, "p", "Enter", "d");
        await waitCount(false);
        assert.equal(await list(), false);
        await press(page, "z");
        await waitCount("▲2");

        await page.setViewport({ width: 360, height: 640 });
        await page.waitForFunction(() => innerWidth === 360);
        const hasDetail = () => page.$eval("aside", (side) => side.checkVisibility());
        assert(await hasDetail());
        await page.locator("button[aria-expanded]").click();
        assert.equal(((await list()) as string[]).length, 2);
        assert(!await hasDetail());
        // What is typed is seen; then the list is back.
        await press(page, "Enter", "Enter");
        await page.waitForSelector("textarea");
        assert(await hasDetail());
        assert.equal(await list(), false);
        await press(page, "Escape");
        assert.equal(((await list()) as string[]).length, 2);
        assert.equal(await page.$eval("body", (body) => body.scrollWidth), 360);
        await page.locator("button[aria-expanded]").click();
        assert(await hasDetail());
        await page.close();
      });

      await t.step("Validate: errors, a DTD that cannot be read, and a long message", async () => {
        const page = await visit(browser);
        const count = () => page.$eval("button[aria-expanded]", (button) => button.textContent);
        // Found and read at once, as for `seen` below: the page draws marks and entries again after a key.
        const color = (selector: string) =>
          page.evaluate((selector) => getComputedStyle(document.querySelector(selector)!).color, selector);
        const whole = () => page.$eval("[data-whole]", (whole) => whole.checkVisibility() && whole.textContent);
        const doctype =
          '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">';
        await open(
          page,
          await onDisk("app.plist", `${doctype}\n<plist version="1.0"><dict><string>a</string></dict></plist>`),
        );
        await waitStatus(page, "opened app.plist");
        await press(page, "p");
        assert.equal(await count(), "✖1");
        const error = await text(page, "[data-problems] [aria-selected=true]");
        assert.equal(error, "✖<string> is not allowed here in <dict>; expected <key>");
        assert.match((await selected(page))!, /✖<string>/);
        assert.equal(await page.$eval("[data-problem] [role=img]", (mark) => mark.ariaLabel), "Error");
        const red = await color("[data-problem] [role=img]");
        assert.equal(await color("button[aria-expanded] [role=img]"), red);
        assert.equal(await whole(), false);
        // Mended, it goes.
        await press(page, "Escape", "d");
        await page.waitForFunction(() => !document.querySelector("button[aria-expanded]")!.checkVisibility());
        await press(page, "z");

        await open(
          page,
          await onDisk(
            "catalog.xml",
            '<!DOCTYPE catalog SYSTEM "catalog.dtd">\n<catalog><a id="x"/><a id="x"/></catalog>',
          ),
        );
        await waitStatus(page, "opened catalog.xml");
        await press(page, "p");
        assert.equal(await count(), "▲3");
        assert.notEqual(await color("[data-problem] [role=img]"), red);
        const message = "not validated: a web page cannot read the DTD beside the file: catalog.dtd";
        await press(page, "Home");
        assert.equal(await text(page, "[data-problems] [aria-selected=true]"), `▲${message}`);
        assert.equal(await whole(), false);

        // A phone cuts it: the bottom row has all of it.
        await page.setViewport({ width: 360, height: 640 });
        await page.waitForFunction(() => document.querySelector("[data-whole]")!.checkVisibility());
        assert.equal(await whole(), message);
        const fits = await page.$eval("[data-whole]", (whole) => {
          const [row, button] = [whole.parentElement!, document.querySelector("button[aria-expanded]")!];
          return row.scrollWidth <= innerWidth && whole.scrollHeight <= row.clientHeight &&
            innerWidth - button.getBoundingClientRect().right < 10 &&
            row.getBoundingClientRect().bottom <= innerHeight;
        });
        assert(fits);
        await press(page, "ArrowDown");
        assert.equal(await whole(), false);
        await press(page, "Home");
        assert.equal(await whole(), message);
        await press(page, "Escape");
        assert.equal(await whole(), false);
        await page.close();
      });

      await t.step("HTML: opened, fixed, and saved as it was", async () => {
        const page = await visit(browser);
        const entries = () =>
          page.$$eval(
            "[data-problem]",
            (all) =>
              all.map((entry) => (entry.getAttribute("aria-selected") === "true" ? "*" : "") + entry.textContent),
          );
        const [div, center, p] = [
          "●<DIV> and </div> differ in upper and lower caseFix",
          "●<center> is no longer part of HTML",
          "●<P> and </p> differ in upper and lower caseFix",
        ];
        const before = "<!DOCTYPE html>\n<DIV>a<br>b</div>\n<center>c</center>\n<P>d</p>\n<ul><li>e<li>f</ul>\n";
        await open(page, await onDisk("page.html", before));
        await waitStatus(page, "opened page.html");
        await press(page, "p");
        assert.deepEqual(await entries(), [`*${div}`, center, p]);
        // One that is not the chosen one: the one after it is chosen, or the last.
        await page.locator("[data-problem='2'] [data-fix]").click();
        assert.deepEqual(await entries(), [div, `*${center}`]);
        assert.equal(await selected(page), "▸●<center>");
        // By key; the chosen one has none.
        await press(page, "m");
        await waitStatus(page, "no fix");
        assert.deepEqual(await entries(), [div, `*${center}`]);
        await press(page, "ArrowUp", "m");
        assert.deepEqual(await entries(), [`*${center}`]);
        const fixed = before.replace("DIV", "div").replace("<P>", "<p>");
        assert.equal(await saved(page, "page.html"), fixed);
        await press(page, "z", "z");
        assert.equal(await saved(page, "page.html"), before);

        // A phone cuts the message, not the button.
        await page.setViewport({ width: 360, height: 640 });
        await page.waitForFunction(() => innerWidth === 360);
        await press(page, "Escape", "p");
        const seen = await page.$$eval("[data-fix]", (all) =>
          all.map((button) => {
            const { right, width } = button.getBoundingClientRect();
            return width > 20 && right <= innerWidth;
          }));
        assert.deepEqual(seen, [true, true]);
        await page.setViewport({ width: 800, height: 600 });
        // The last one goes, and the list with it.
        await open(page, await onDisk("one.htm", "<P>d</p>"));
        await waitStatus(page, "opened one.htm");
        await press(page, "p", "m");
        await page.waitForFunction(() => !document.querySelector("[data-problems]")!.checkVisibility());
        assert(await page.$eval("[role=tree]", (tree) => tree === document.activeElement));

        // A text gets a tag for its Attribute: one is proposed.
        await press(page, "ArrowRight", "ArrowRight", "Tab", "a");
        await page.waitForSelector("textarea");
        assert.equal(await page.$eval("textarea", (area) => area.value), "span");
        await press(page, "Enter");
        await type(page, "id");
        await press(page, "Enter");
        await type(page, "x");
        await press(page, "Enter");
        assert.equal(await saved(page, "one.htm"), '<p><span id="x">d</span></p>');

        // Without anything in it, it opens as text.
        await open(page, await onDisk("empty.html", ""));
        await waitStatus(page, "opened empty.html");
        await page.locator("xpath/.//header//button[.='Tree']").click();
        await waitStatus(page, "there is no tree yet");
        await page.locator(".cm-content").click();
        await page.keyboard.type("<p>a");
        await click(page, "Apply");
        await waitStatus(page, "applied");
        await press(page, "Escape");
        await page.waitForSelector("[role=treeitem]");
        assert.deepEqual(await rows(page), ["▾<p>", "*a"]);
        assert.equal(await saved(page, "empty.html"), "<p>a");
        await page.close();
      });

      await t.step("Markdown: the text of closed rows, fixed, changed, and saved as it was", async () => {
        const page = await visit(browser);
        const before = "# One\n\nTwo *three*\nfour\n\n### Five\n\n- [ ] six\n\n```\n<b>\n```\n";
        await open(page, await onDisk("page.md", before));
        await waitStatus(page, "opened page.md");
        await page.waitForFunction(() => document.querySelector("[role=tree]")!.textContent!.includes("●"));
        assert.deepEqual(await rows(page), [
          '*▸<heading level="1"> One',
          "▸<paragraph> Two three four",
          '▸●<heading level="3"> Five',
          '▾<list type="bullet" tight="true">',
          '▸<item completed="false"> six',
          "▸<code_block> <b>",
        ]);
        await press(page, "ArrowRight", "p", "m");
        assert.deepEqual((await rows(page)).slice(0, 4), [
          '▾<heading level="1">',
          "One",
          "▸<paragraph> Two three four",
          '*▸<heading level="2"> Five',
        ]);
        // What is inserted goes after the block, not into it.
        await press(page, "Escape", "a");
        await type(page, "new");
        await press(page, "Enter");
        const fixed = before.replace("###", "##");
        assert.equal(await saved(page, "page.md"), fixed.replace("Five\n", "Five\n\nnew\n"));
        await press(page, "z", "End", "Tab", "a");
        await type(page, "info");
        await press(page, "Enter");
        await type(page, "html");
        await press(page, "Enter");
        assert.equal(await saved(page, "page.md"), fixed.replace("```\n<", "```html\n<"));
        await press(page, "Escape", "z", "z");
        assert.equal(await saved(page, "page.md"), before);

        // Its names are fixed: a click only chooses the line.
        await clickRow(page, "<heading");
        assert.equal(await page.$("[data-name]"), null);
        await (await (await part(page, "=level"))!.$("span"))!.click();
        assert.equal(await page.$("textarea"), null);
        assert.equal(await page.$eval("[data-part='=level']", (each) => each.ariaSelected), "true");

        // A long text is cut where the row ends.
        await page.setViewport({ width: 360, height: 640 });
        await open(page, await onDisk("long.md", `${"word ".repeat(100)}\n`));
        await waitStatus(page, "opened long.md");
        const ends = await page.$eval("[role=treeitem]", (row) => row.getBoundingClientRect().right <= innerWidth);
        assert(ends);
        await page.close();
      });

      await t.step("a press and marked text outlive a check", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("press.xml", '<r>\n  <a id="x"/>\n  <b id="x"/>\n</r>\n'));
        await waitStatus(page, "opened");
        await waitRest();
        await clickRow(page, "<b");
        await press(page, "J", "K", "d", "z");
        const box = (await (await page.$('xpath/.//*[@role="treeitem"][contains(., "<a")]'))!.boundingBox())!;
        await page.mouse.move(box.x + 60, box.y + 10);
        await page.mouse.down();
        await waitRest();
        await page.mouse.up();
        assert.match((await selected(page))!, /<a /);
        await press(page, "J");
        await page.evaluate(() => getSelection()!.selectAllChildren(document.querySelector("[data-part]")!));
        await waitRest();
        assert.equal(await page.evaluate(() => getSelection()!.toString().includes("a")), true);
        await page.close();
      });

      await t.step("100,000 Problems to the end", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("much.xml", `<r>${'<a id="x"/>\n'.repeat(100_000)}</r>`));
        await waitStatus(page, "opened much.xml");
        await press(page, "p", "End");
        assert.match((await text(page, "[data-problems] [aria-selected=true]"))!, /100000 of 100000/);
        assert((await page.$$("[data-problem]")).length < 60);
        const seen = await page.evaluate(() => {
          const entry = document.querySelector("[data-problems] [aria-selected=true]")!;
          const [box, list] = [
            entry.getBoundingClientRect(),
            entry.closest("[data-problems]")!.getBoundingClientRect(),
          ];
          return box.top >= list.top - 1 && box.bottom <= list.bottom + 1;
        });
        assert(seen);
        // As long as the user looks elsewhere in the list, it stays there.
        await page.$eval("[data-problems]", (list) => list.scrollTop = 0);
        await page.waitForSelector("[data-problem='0']");
        await page.close();
      });

      await t.step("each field, by key and by mouse", async () => {
        const enter = async (page: Page, text: string) => {
          await retype(page, text);
          await press(page, "Enter");
        };
        const away = async (page: Page, text: string) => {
          await retype(page, text);
          await clickRow(page, "<r>");
          assert.equal(await selected(page), "▾<r>", "the press does what it does");
        };
        const value = async (page: Page, name: string) => (await (await part(page, name))!.$("[data-value]"))!.click();
        const edits: [string, string, string[], string, string][] = [
          ["<b", "content", ["Enter"], "z", LINES.replace("<b>t</b>", "<z>t</z>")],
          ["<a", "=x", ["Tab", "ArrowDown", "e"], "2 >", LINES.replace("'1'", "'2 >'")],
        ];
        for (const [row, name, keys, typed, expected] of edits) {
          const byKey = async (page: Page) => {
            await press(page, ...keys);
            await enter(page, typed);
          };
          const byMouse = async (page: Page) => {
            await value(page, name);
            await away(page, typed);
          };
          assert.equal(await edited("field.xml", row, byKey), expected);
          assert.equal(await edited("field.xml", row, byMouse), expected);
        }
        const inText = async (page: Page, end: (page: Page, text: string) => Promise<void>) => {
          const area = (await part(page, "content"))!;
          await area.click();
          await end(page, "u");
        };
        const comment = LINES.replace("<!--c-->", "<!--u-->");
        assert.equal(await edited("field.xml", "<!--", (page) => inText(page, enter)), comment);
        assert.equal(await edited("field.xml", "<!--", (page) => inText(page, away)), comment);

        const added = LINES.replace("x='1'", "x='1' y=\"3\"");
        const add = async (page: Page) => {
          await type(page, "y");
          await press(page, "Enter");
          await type(page, "3");
          await press(page, "Enter");
        };
        const byKey = async (page: Page) => {
          await press(page, "Tab", "a");
          await add(page);
          // It is the chosen one, and the keys stay in the Detail panel.
          assert.equal(await text(page, "[role=option][aria-selected=true]"), "y3");
          assert(await page.$eval("[role=listbox]", (panel) => panel === document.activeElement));
          await press(page, "Escape");
        };
        assert.equal(await edited("field.xml", "<a", byKey), added);
        const byMouse = async (page: Page) => {
          await (await part(page, "add"))!.click();
          await add(page);
        };
        assert.equal(await edited("field.xml", "<a", byMouse), added);
        // A text gets a tag first.
        const toText = async (page: Page) => {
          await press(page, "ArrowRight", "ArrowRight", "Tab", "a");
          await enter(page, "i");
          await add(page);
          await press(page, "Escape");
        };
        const tagged = LINES.replace(">t<", '><i y="3">t</i><');
        assert.equal(await edited("field.xml", "<b", toText), tagged);
        const leaves = async (page: Page) => {
          await press(page, "ArrowRight", "ArrowRight", "Tab", "a");
          await away(page, "i");
          assert.equal(await page.$("textarea"), null);
        };
        assert.equal(await edited("field.xml", "<b", leaves), LINES.replace(">t<", "><i>t</i><"));
        const without = LINES.replace(" x='1'", "");
        const renamed = LINES.replace("x=", "q=");
        assert.equal(await edited("field.xml", "<a", (page) => press(page, "Tab", "j", "d")), without);
        const attribute = (label: string) => async (page: Page) => {
          await dots((await part(page, "=x"))!);
          await choose(page, label);
        };
        assert.equal(await edited("field.xml", "<a", attribute("Delete")), without);
        const rename = async (page: Page) => {
          await press(page, "Tab", "j", "n");
          await enter(page, "q");
        };
        assert.equal(await edited("field.xml", "<a", rename), renamed);
        const nameByMouse = async (page: Page) => {
          await (await (await part(page, "=x"))!.$("[data-name]"))!.click();
          // The box stands where the name was, the value beside it; a press on the value changes nothing.
          const [box, beside, panel] = await page.$eval(
            "textarea",
            (area) =>
              [area, area.parentElement!.nextElementSibling!, area.closest("[role=listbox]")!].map((each) => {
                const { left, right, top, bottom } = each.getBoundingClientRect();
                return { left, right, top, bottom, text: each.textContent };
              }),
          );
          assert(box.left - panel.left < 20 && box.right - box.left <= (panel.right - panel.left) / 2);
          assert(beside.left >= box.right && beside.right <= panel.right && beside.top < box.bottom);
          assert.equal(beside.text, "1");
          await page.mouse.click(beside.left + 3, beside.top + 6);
          assert(await page.$eval("textarea", (area) => area === document.activeElement));
          await away(page, "q");
        };
        assert.equal(await edited("field.xml", "<a", nameByMouse), renamed);
        // Cancelled, the keys are for that Attribute; a refusal keeps what was typed; a long name takes more lines.
        const escaped = async (page: Page) => {
          const name = async () => (await (await part(page, "=x"))!.$("[data-name]"))!.click();
          await name();
          await retype(page, "q w");
          await press(page, "Enter");
          assert.match((await text(page, "[role=alert]"))!, /✖.+/);
          assert.equal(await page.$eval("textarea", (area) => area.value), "q w");
          const height = () => page.$eval("textarea", (area) => area.offsetHeight);
          const low = await height();
          await retype(page, "long".repeat(20));
          assert(await height() > low * 1.5);
          await press(page, "Escape");
          assert.equal(await page.$("textarea"), null);
          await press(page, "d");
        };
        assert.equal(await edited("field.xml", "<a", escaped), without);
        // The word "tag" is not a name.
        const onTag = async (page: Page) => {
          await (await (await part(page, "content"))!.$("span"))!.click();
          assert.equal(await page.$("textarea"), null);
        };
        assert.equal(await edited("field.xml", "<a", onTag), LINES);
        const renameByMenu = async (page: Page) => {
          await attribute("Rename")(page);
          await away(page, "q");
        };
        assert.equal(await edited("field.xml", "<a", renameByMenu), renamed);
      });

      await t.step("a refusal keeps what was typed", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("refused.xml", LINES));
        await waitStatus(page, "opened");
        await clickRow(page, "<b");
        await press(page, "Enter");
        await retype(page, "b c");
        const typed = () => page.$eval("textarea", (area) => area === document.activeElement && area.value);
        const refused = async () => {
          assert.match((await text(page, "[role=alert]"))!, /✖.+/);
          assert.equal(await typed(), "b c");
          assert.equal(await selected(page), "▸<b>");
        };
        await press(page, "Enter");
        await refused();
        // Nor does anything else happen by mouse or key.
        await clickRow(page, "<a");
        await refused();
        await chord(page, "Control", "s");
        await refused();
        await click(page, "Open");
        await refused();
        await press(page, "ArrowLeft", "Backspace", "Enter");
        assert.equal(await selected(page), "▸<bc>");
        // Cancelled, nothing is changed; an unchanged field makes no change either.
        await press(page, "z", "Enter");
        await retype(page, "gone");
        await press(page, "Escape");
        await press(page, "Enter", "Enter");
        assert.equal(await selected(page), "▸<b>");
        assert(await isOff(page, "Undo"));
        // A name that is there already.
        await clickRow(page, "<a");
        await press(page, "Tab", "a");
        await type(page, "x");
        await press(page, "Enter");
        assert.match((await text(page, "[role=alert]"))!, /already here/);
        await press(page, "Escape", "Escape");
        assert(await page.$eval("[role=tree]", (tree) => tree === document.activeElement));

        // Leaving with an open field asks.
        await press(page, "Enter");
        await type(page, "z");
        const question = new Promise<string>((resolve) =>
          page.once("dialog", (dialog) => {
            resolve(dialog.type());
            dialog.accept();
          })
        );
        await page.close({ runBeforeUnload: true });
        assert.equal(await question, "beforeunload");
      });

      await t.step("where an insert goes, and lines in a text", async () => {
        const page = await visit(browser);
        const crlf = "<r>\r\n  <a>one\ntwo\r\nthree</a>\r\n</r>\r\n";
        await open(page, await onDisk("lines.xml", crlf));
        await waitStatus(page, "opened");
        await press(page, "ArrowDown", "ArrowRight", "ArrowRight", "Enter");
        await type(page, "!");
        await chord(page, "Shift", "Enter");
        await type(page, "é");
        // Undo in the field is the field's own.
        await press(page, "x", "Backspace", "Enter");
        const typed = crlf.replace("three", "three!\r\né");
        assert.equal(await saved(page, "lines.xml"), typed);

        await clickRow(page, "<r>");
        await press(page, "a");
        const place = () => text(page, "[role=listbox] [aria-pressed=true]");
        assert.equal(await place(), "inside", "the root has nothing beside it");
        await press(page, "Tab", "Tab", "Tab");
        assert.equal(await place(), "inside");
        await press(page, "Escape");
        await clickRow(page, "<a>");
        await press(page, "a");
        assert.equal(await place(), "after");
        await click(page, "before");
        await type(page, "<n/>");
        await click(page, "Insert");
        assert.equal(await saved(page, "lines.xml"), typed.replace("<a>", "<n/>\r\n  <a>"));

        // A hidden Detail panel shows while something is typed.
        const width = () => page.$eval("aside", (side) => side.offsetWidth);
        await press(page, "i");
        assert.equal(await width(), 6);
        await press(page, "Enter");
        assert(await width() > 200);
        await press(page, "Escape");
        assert.equal(await width(), 6);
        await page.close();
      });

      await t.step("menus", async () => {
        const page = await visit(browser);
        await click(page, "Try an example");
        await waitStatus(page, "opened");
        const menus = async () => (await page.$$("[role=menu]")).length;
        const row = (await page.$('xpath/.//*[@role="treeitem"][contains(., "USD")]'))!;
        await row.click({ button: "right" });
        assert.equal(await menus(), 1);
        assert.match((await selected(page))!, /USD/);
        await press(page, "ArrowDown", "ArrowUp", "ArrowUp");
        assert.equal(await page.evaluate(() => document.activeElement!.textContent), "Deleted");
        await press(page, "Escape");
        assert.equal(await menus(), 0);
        // Its button opens and closes it.
        const mark = async () => (await (await selectedRow(page)).$("[data-menu]"))!;
        await (await mark()).click();
        assert.equal(await menus(), 1);
        await choose(page, "Paste");
        await waitStatus(page, "nothing copied yet");
        await (await mark()).click();
        const box = (await (await mark()).boundingBox())!;
        await page.mouse.click(box.x + 3, box.y + 5);
        assert.equal(await menus(), 0);
        // A key does the same in it.
        await (await mark()).click();
        await press(page, "d");
        assert.equal(await menus(), 0);
        assert(!(await rows(page)).join().includes("USD"));
        // It fits in a small window.
        await page.setViewport({ width: 300, height: 360 });
        await page.waitForFunction(() => innerWidth === 300);
        await new Promise((resolve) => setTimeout(resolve, 200));
        await clickRow(page, "<catalog>");
        await (await mark()).click();
        const inside = await page.$eval("[role=menu]", (menu) => {
          const { left, top, right, bottom } = menu.getBoundingClientRect();
          return left >= 0 && top >= 0 && right <= innerWidth && bottom <= innerHeight;
        });
        assert(inside);
        await page.close();
      });

      await t.step("copy and paste", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("copy.xml", LINES));
        await waitStatus(page, "opened");
        await clickRow(page, "<b");
        await press(page, "c");
        await waitStatus(page, "copied");
        await clickRow(page, "<a");
        await press(page, "v", "Enter");
        const pasted = LINES.replace("/>\n", "/>\n  <b>t</b>\n");
        assert.equal(await saved(page, "copy.xml"), pasted);
        await press(page, "z");
        // The browser's own Copy and Paste, as its shortcuts give them.
        const given = await page.evaluate(() => {
          const send = (type: string, text?: string) => {
            const clipboardData = new DataTransfer();
            if (text) clipboardData.setData("text/plain", text);
            // It takes the text only so.
            const firefox = { data: text ?? "", dataType: "text/plain" };
            const event = new ClipboardEvent(type, { ...firefox, clipboardData, bubbles: true, cancelable: true });
            document.activeElement!.dispatchEvent(event);
            return event.clipboardData!.getData("text/plain");
          };
          const copied = [send("copy"), send("cut")];
          send("paste", "<other/>");
          return copied;
        });
        assert.deepEqual(given, ["<a x='1'/>", "<a x='1'/>"]);
        assert.equal(await page.$eval("textarea", (area) => area.value), "<other/>");
        await press(page, "Enter");
        assert.equal(
          await saved(page, "copy.xml"),
          LINES.replace("  <a x='1'/>", "").replace("\n\n  <b>t</b>", "\n  <b>t</b>\n  <other/>"),
        );
        // Cut and put in again, somewhere else.
        await press(page, "X");
        await waitStatus(page, "cut: v inserts it");
        await clickRow(page, "<r>");
        await press(page, "v", "Enter");
        assert.equal(await selected(page), "<other>");
        await page.close();
      });

      await t.step("several Nodes, by key and by mouse", async () => {
        const all = "<r>\n  <a/>\n  <b>\n    <c/>\n  </b>\n  <d/>\n  <e/>\n</r>\n";
        const page = await visit(browser);
        await open(page, await onDisk("several.xml", all));
        await waitStatus(page, "opened");
        const marked = async () => (await rows(page)).filter((row) => row.startsWith("*")).join("").replace("▾", "");
        const panel = () => text(page, "[role=listbox]");
        const isWhole = () => page.$eval("[role=tree]", (tree) => tree.querySelectorAll("[data-current]").length === 1);

        await clickRow(page, "<a>");
        await chord(page, "Shift", "ArrowDown");
        assert.equal(await marked(), "*<a>*<b>*<c>");
        assert.equal(await panel(), "2 selected");
        assert(await isWhole());
        await chord(page, "Shift", "ArrowDown");
        await chord(page, "Shift", "ArrowUp");
        assert.equal(await marked(), "*<a>*<b>*<c>");
        // What one Node only can do says so.
        for (const key of ["K", "a", "Enter"]) {
          await press(page, key);
          await waitStatus(page, "one Node only");
          await press(page, "Shift");
        }
        assert.equal(await page.$("textarea"), null);

        const shiftClick = async (label: string) => {
          await page.keyboard.down("Shift");
          await clickRow(page, label);
          await page.keyboard.up("Shift");
        };
        await clickRow(page, "<d>");
        await shiftClick("<a>");
        assert.equal(await marked(), "*<a>*<b>*<c>*<d>");
        await shiftClick("<e>");
        assert.equal(await marked(), "*<d>*<e>", "from where it began");
        await shiftClick("<c>");
        assert.equal(await marked(), "*<b>*<c>*<d>", "what holds it");
        await shiftClick("<r>");
        await waitStatus(page, "side by side");
        assert.equal(await marked(), "*<b>*<c>*<d>");

        // A menu on any of them is for all; its Unwrap is off.
        const row = (await page.$('xpath/.//*[@role="treeitem"][contains(., "<c>")]'))!;
        await row.click({ button: "right" });
        assert.equal(await marked(), "*<b>*<c>*<d>");
        await choose(page, "Unwrap");
        await waitStatus(page, "one Node only");
        await (await page.$("[data-current] [data-menu]"))!.click();
        await choose(page, "Wrap");
        await type(page, "w");
        await press(page, "Enter");
        const wrapped = "<r>\n  <a/>\n  <w>\n    <b>\n      <c/>\n    </b>\n    <d/>\n  </w>\n  <e/>\n</r>\n";
        assert.equal(await saved(page, "several.xml"), wrapped);
        assert.equal(await marked(), "*<w>");
        await press(page, "z");

        await clickRow(page, "<b>");
        await chord(page, "Shift", "ArrowDown");
        await press(page, "X");
        await waitStatus(page, "cut: v inserts it");
        await clickRow(page, "<e>");
        await press(page, "v", "Enter");
        assert.equal(
          await saved(page, "several.xml"),
          "<r>\n  <a/>\n  <e/>\n  <b>\n    <c/>\n  </b>\n  <d/>\n</r>\n",
        );
        await clickRow(page, "<a>");
        await chord(page, "Shift", "ArrowDown");
        await press(page, "ArrowDown");
        assert.equal(await marked(), "*<b>", "a move ends it");
        await page.close();
      });

      await t.step("Nodes dragged with the mouse", async () => {
        const all = "<r>\n  <a/>\n  <b>\n    <c/>\n  </b>\n  <!--d-->\n  <d/>\n  <e>\n    text\n  </e>\n</r>\n";
        const page = await visit(browser);
        await open(page, await onDisk("drag.xml", all));
        await waitStatus(page, "opened");
        const box = async (label: string) => {
          const row = await page.$(`xpath/.//*[@role="treeitem"][contains(., '${label}')]`);
          assert(row, `no row ${label}`);
          return (await row.boundingBox())!;
        };
        const hold = async (label: string) => {
          const { x, y } = await box(label);
          await page.mouse.move(x + 90, y + 10);
          await page.mouse.down();
          await page.mouse.move(x + 90, y + 13);
          assert.equal(await page.$("[data-chip]"), null, "not yet a drag");
        };
        /** `down`: from 0 to 1 in the row. `depth`: how far in. */
        const over = async (label: string, down: number, depth = 7) => {
          const { x, y } = await box(label);
          await page.mouse.move(x + 8 + depth * 12, y + down * 20, { steps: 3 });
        };
        /** What shows where it would go. */
        const mark = () =>
          page.$eval("[role=tree]", (tree) => {
            const line = tree.querySelector<HTMLElement>("[data-line]")!;
            const into = tree.querySelector("[data-into]")?.textContent;
            if (into) return `in ${into}`;
            if (line.hidden) return (tree as HTMLElement).dataset.drop ?? "";
            const { left, top } = line.getBoundingClientRect();
            const rows = [...tree.querySelectorAll("[role=treeitem]")].map((row) => row.getBoundingClientRect());
            return `${rows.filter((row) => row.top < top).length}, ${(left - rows[0].left - 4) / 12} deep`;
          });
        const text = () => saved(page, "drag.xml");
        const undone = async () => {
          await press(page, "z");
          assert.equal(await text(), all);
        };
        const marked = async () => (await rows(page)).filter((row) => row.startsWith("*")).join("").replace("▾", "");

        // Down, with its comment, which has a colour too.
        await hold("<d>");
        await over("<e>", 0.5);
        assert.equal(await page.$eval("[data-chip]", (chip) => chip.textContent), "<d>");
        assert.deepEqual(await page.$$eval("[data-along]", (rows) => rows.map((row) => row.textContent)), ["<!--d-->"]);
        assert.equal(await mark(), "in ▸<e>");
        await over("<e>", 0.1);
        assert.equal(await mark(), "none", "it is there already");
        await over("<e>", 0.9, 1);
        assert.equal(await mark(), "7, 1 deep");
        await page.mouse.up();
        assert.equal(await page.$("[data-chip], [data-along], [data-drop]"), null);
        assert.equal(await marked(), "*<d>");
        assert.equal(
          await text(),
          "<r>\n  <a/>\n  <b>\n    <c/>\n  </b>\n  <e>\n    text\n  </e>\n  <!--d-->\n  <d/>\n</r>\n",
        );
        await undone();

        // Up, as the first child of an open Element.
        await hold("<d>");
        await over("<b>", 0.9);
        assert.equal(await mark(), "3, 2 deep");
        await page.mouse.up();
        assert.equal(
          await text(),
          "<r>\n  <a/>\n  <b>\n    <!--d-->\n    <d/>\n    <c/>\n  </b>\n  <e>\n    text\n  </e>\n</r>\n",
        );
        await undone();

        // Below the last row of an Element, the pointer chooses how deep.
        await hold("<a>");
        await over("<c>", 0.9, 5);
        assert.equal(await mark(), "4, 2 deep");
        await over("<c>", 0.9, 1);
        assert.equal(await mark(), "4, 1 deep");

        // Escape, and then the release does nothing.
        await press(page, "d", "Escape");
        assert.equal(await mark(), "");
        await over("<b>", 0.5);
        assert.equal(await page.$("[data-chip]"), null);
        await page.mouse.up();
        assert.equal(await marked(), "*<a>");
        assert.equal(await text(), all);

        // Beside the root, on itself and out of the tree there is no place.
        await hold("<b>");
        await over("<r>", 0.1);
        await waitStatus(page, "beside the root");
        await over("<c>", 0.5);
        assert.equal(await mark(), "none");
        assert.equal(await page.$eval("[role=status]", (status) => status.textContent), "");
        await over("<e>", 0.5);
        await page.mouse.move(400, 10, { steps: 3 });
        assert.equal(await mark(), "none");
        await page.mouse.up();
        assert.equal(await text(), all);
        assert.equal(await marked(), "*<b>");

        // Of several, any takes all. A row that was opened on the way closes again.
        await clickRow(page, "<a>");
        await chord(page, "Shift", "ArrowDown");
        await hold("<c>");
        await over("<e>", 0.5);
        assert.equal(await page.$eval("[data-chip]", (chip) => chip.textContent), "2 Nodes");
        await page.waitForSelector("text/▾");
        await page.waitForFunction(() => document.querySelector("[role=tree]")!.textContent!.includes("text"));
        assert.equal(await marked(), "*<a>*<b>*<c>");
        await over("<e>", 0.1, 1);
        assert.equal(await mark(), "6, 1 deep");
        await page.mouse.up();
        assert((await rows(page)).includes("▸<e>"));
        assert.equal(await marked(), "*<a>*<b>*<c>");
        assert.equal(
          await text(),
          "<r>\n  <!--d-->\n  <d/>\n  <a/>\n  <b>\n    <c/>\n  </b>\n  <e>\n    text\n  </e>\n</r>\n",
        );
        await undone();

        // The right button ends it, without a menu.
        await hold("<a>");
        await over("<e>", 0.5);
        await page.mouse.down({ button: "right" });
        assert.equal(await mark(), "");
        assert.equal(await page.$("[role=menu]"), null);
        await page.mouse.up({ button: "right" });
        await page.mouse.up();
        assert.equal(await page.$("[role=menu]"), null);

        // Under the Filter there is none.
        await press(page, "/");
        await page.keyboard.type("a");
        await press(page, "Enter", "f");
        const { x, y } = await box("<a>");
        await page.mouse.move(x + 50, y + 10);
        await page.mouse.down();
        await page.mouse.move(x + 50, y - 10, { steps: 3 });
        await waitStatus(page, "filter");
        assert.equal(await page.$("[data-chip]"), null);
        await page.mouse.up();
        await press(page, "Escape");
        assert.equal(await text(), all);

        // Two clicks still open a row.
        await clickRow(page, "<e>", 2);
        assert.equal((await rows(page))[6], "*▾<e>");
        await page.close();
      });

      await t.step("a drag at the edge scrolls, a finger only scrolls", async () => {
        const page = await visit(browser);
        const many = Array.from({ length: 200 }, (_, at) => `  <n${at}/>\n`).join("");
        await open(page, await onDisk("edge.xml", `<r>\n${many}</r>\n`));
        await waitStatus(page, "opened");
        const tree = (await (await page.$("[role=tree]"))!.boundingBox())!;
        const top = () => page.$eval("[role=tree]", (tree) => tree.scrollTop);
        await page.mouse.move(100, tree.y + 50);
        await page.mouse.down();
        await page.mouse.move(100, tree.y + tree.height - 3, { steps: 5 });
        await page.waitForFunction(() => document.querySelector("[role=tree]")!.scrollTop > 200);
        await page.mouse.move(100, tree.y + tree.height / 2, { steps: 3 });
        const rested = await top();
        // Longer than two frames.
        await new Promise((resolve) => setTimeout(resolve, 100));
        assert(Math.abs(await top() - rested) < 2, "it stops away from the edge");
        await page.mouse.wheel({ deltaY: 300 });
        await page.waitForFunction((from) => document.querySelector("[role=tree]")!.scrollTop > from, {}, rested + 200);
        await page.mouse.up();
        const [before, after] = (await rows(page)).join().match(/<n(\d+)>,\*<n1>,<n(\d+)>/)!.slice(1).map(Number);
        assert(before > 20 && after === before + 1);
        await page.close();

        if (name === "firefox") return;
        const phone = await browser.newPage();
        await phone.emulate({
          viewport: { width: 360, height: 640, hasTouch: true, isMobile: true },
          userAgent: await browser.userAgent(),
        });
        await phone.goto(url);
        await open(phone, await onDisk("edge.xml", `<r>\n${many}</r>\n`));
        await waitStatus(phone, "opened");
        await phone.touchscreen.touchStart(100, 350);
        for (let y = 340; y > 200; y -= 10) await phone.touchscreen.touchMove(100, y);
        assert.equal(await phone.$("[data-chip]"), null);
        await phone.touchscreen.touchEnd();
        await phone.waitForFunction(() => document.querySelector("[role=tree]")!.scrollTop > 50);
        assert(await isOff(phone, "Undo"));
        await phone.close();
      });

      await t.step("a text of only white space shows signs", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("space.xml", `<r xml:space="preserve">\r\n\t <a/> <b/></r>`));
        await waitStatus(page, "opened space.xml");
        assert.deepEqual((await rows(page)).slice(1), ["↵→·", "<a>", "·", "<b>"]);
        await page.close();
      });

      await t.step("nothing is lost unasked", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("one.xml", "<r><a/><b/></r>"));
        await waitStatus(page, "opened one.xml");
        const two = await onDisk("two.xml", "<second/>");
        await press(page, "End", "Delete");
        await open(page, two);
        await page.waitForSelector("dialog");
        await press(page, "Escape");
        assert.deepEqual(await rows(page), ["▾<r>", "*<a>"]);
        await open(page, two);
        await page.waitForSelector("dialog");
        await press(page, "Enter");
        await page.waitForFunction(() => /download/.test(document.querySelector("dialog")?.textContent ?? ""));
        await press(page, "Enter");
        await waitStatus(page, "opened two.xml");
        assert.deepEqual(await downloaded("one.xml"), encode("<r><a/></r>"));
        assert.deepEqual(await rows(page), ["*<second>"]);

        await open(page, `${folder}/one.xml`);
        await waitStatus(page, "opened one.xml");
        await press(page, "End", "d");
        const question = new Promise<string>((resolve) =>
          page.once("dialog", (dialog) => {
            resolve(dialog.type());
            dialog.accept();
          })
        );
        await page.close({ runBeforeUnload: true });
        assert.equal(await question, "beforeunload");
      });

      await t.step("syntax colors in the tree and in the text", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("colors.xml", `<r>\n  <!--c-->\n  <a k="一b"/>\n</r>\n`));
        await waitStatus(page, "opened colors.xml");
        await press(page, "/");
        await page.keyboard.type("b");
        await press(page, "Enter");
        const row = "[role=treeitem][aria-selected=true]";
        const tag = ["muted <", "tag a", "name k", "muted ="];
        assert.deepEqual(await colors(page, row), [...tag, 'value "一', "accent b", 'value "', "muted >"]);
        await press(page, "Escape");
        await press(page, "x");
        const line = (number: number) => `.cm-line:nth-child(${number})`;
        const ends = ['value "一b"', "muted />"];
        assert.deepEqual(await colors(page, line(3)), [...tag, ...ends]);
        assert.deepEqual(await colors(page, line(2)), ["muted italic <!--c-->"]);
        await press(page, "ArrowUp", "ArrowUp", "End");
        await page.keyboard.type("<!--");
        assert.deepEqual(await colors(page, line(2)), ["muted italic   <!--c-->"], "to the end of the next one");
        await press(page, "ArrowDown", "End", "Backspace");
        assert.deepEqual(await colors(page, line(3)), ['muted italic   <a k="一b"/>'], "and further without it");
        await page.close();
      });

      await t.step("the text, and back to the tree", async () => {
        const page = await visit(browser);
        const lines = "<r>\r\n  <a>一😀</a>\r\n  <b/> \t\n</r>\n";
        await open(page, await onDisk("text.xml", lines));
        await waitStatus(page, "opened text.xml");
        await clickRow(page, "<a");
        await press(page, "x");
        assert.equal(await rawText(page), "<r>\n  |<a>一😀</a>\n  <b/> \t\n</r>\n");
        assert.equal(await page.$eval(".cm-line.bg-selected", (line) => line.textContent), "  <a>一😀</a>");
        assert.equal(await text(page, "nav"), "r›a");
        // Every key goes into the text, also those that mean something in the tree.
        await press(page, "End");
        await page.keyboard.type("x?/");
        await press(page, "Enter", "Tab", "z", "Backspace", "Backspace", "Backspace", "Backspace", "Backspace");
        assert.equal(await rawText(page), "<r>\n  <a>一😀</a>x|\n  <b/> \t\n</r>\n");
        assert.match((await text(page, "main:not([hidden])"))!, /changed2:13/);
        await press(page, "ArrowLeft", "ArrowLeft", "ArrowLeft", "ArrowLeft", "ArrowLeft", "Backspace");
        assert.equal(await rawText(page), "<r>\n  <a>一|</a>x\n  <b/> \t\n</r>\n");
        await chord(page, COMMAND, "z");
        assert.equal(await rawText(page), "<r>\n  <a>一😀|</a>x\n  <b/> \t\n</r>\n");
        // As from the browser's own menu.
        await page.$eval(".cm-content", (content) => {
          const again = { inputType: "historyRedo", bubbles: true, cancelable: true };
          content.dispatchEvent(new InputEvent("beforeinput", again));
        });
        assert.equal(await rawText(page), "<r>\n  <a>一|</a>x\n  <b/> \t\n</r>\n");
        await click(page, "Undo");

        await press(page, "Escape");
        assert.match((await text(page, "dialog"))!, /Apply your changes/);
        await press(page, "Escape");
        assert.match(await rawText(page), /\|/);
        await click(page, "Apply");
        await waitStatus(page, "applied");
        await click(page, "Tree");
        assert.deepEqual(await rows(page), ["▾<r>", "*▸<a>", "x\r\n  ", "<b>"]);
        assert.equal(await saved(page, "text.xml"), lines.replace("</a>", "</a>x"));

        // A new line gets the line ending of the file. Cancel drops all of it.
        await click(page, "Text");
        await chord(page, COMMAND, "a");
        await page.keyboard.type("<n>");
        await press(page, "Enter");
        await page.keyboard.type("</n>");
        await chord(page, COMMAND, "s");
        assert.deepEqual(await downloaded("text.xml"), encode("<n>\r\n</n>"));
        await page.keyboard.type("lost");
        await click(page, "Cancel");
        assert.equal((await rawText(page)).replace("|", ""), "<n>\n</n>");
        await page.keyboard.type("lost");
        await press(page, "Escape");
        await click(page, "Drop");
        assert.deepEqual(await rows(page), ["*<n>"]);
        // The step before is the Apply.
        await press(page, "z");
        assert.deepEqual((await rows(page)).length, 4);

        // A single carriage return is no line end, until a line feed is typed behind it. Then the
        // two texts are different, which is told.
        await open(page, await onDisk("return.xml", "<r>a\rb</r>"));
        await click(page, "Discard");
        await waitStatus(page, "opened return.xml");
        await press(page, "x", "End", "ArrowLeft", "ArrowLeft", "ArrowLeft", "ArrowLeft", "ArrowLeft", "Enter");
        await waitStatus(page, "not the same");
        assert.equal((await rawText(page)).replace("|", ""), "<r>a\nb</r>");
        await click(page, "Cancel");
        await click(page, "Tree");
        assert.deepEqual(await rows(page), ["▾<r>", "*a\rb"]);

        await open(page, `${folder}/text.xml`);
        await waitStatus(page, "opened text.xml");
        await click(page, "Text");
        assert.equal(await page.$(".cm-space"), null);
        await click(page, "Whitespace");
        assert.equal((await page.$$(".cm-space, .cm-tab")).length, 2);
        await page.close();
      });

      await t.step("random typing in the text", async () => {
        const page = await visit(browser);
        const start = "\ufeff<r>\r\n  <a>一</a>\n\n<b>😀</b>\r\n</r>\r\n";
        await open(page, await onDisk("random.xml", start));
        await waitStatus(page, "opened random.xml");
        await press(page, "x");
        let seed = 11;
        const random = (below: number) => (seed = (seed * 48271) % 2147483647) % below;
        const moves = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"];
        for (let step = 0; step < 250; step++) {
          const kind = random(12);
          if (kind < 4) {
            const move = moves[random(moves.length)];
            if (random(3)) await press(page, move);
            else await chord(page, "Shift", move);
          } else if (kind < 7) await page.keyboard.type(["a", "一", "😀", " "][random(4)]);
          else if (kind === 7) await press(page, "Enter");
          else if (kind === 8) await press(page, "Backspace");
          else if (kind === 9) await press(page, "Delete");
          else await chord(page, COMMAND, kind === 10 ? "z" : "y");
          // Each line is compared with the core's as it is drawn.
          assert.doesNotMatch((await text(page, "[role=status]"))!, /not the same/, `step ${step}`);
        }
        // Whatever is there now, as the text of a well-formed document: the core has the same.
        await chord(page, COMMAND, "End");
        await page.keyboard.type("-->");
        await chord(page, COMMAND, "Home");
        await page.keyboard.type("<!--");
        await chord(page, COMMAND, "End");
        await page.keyboard.type("<r/>");
        const typed = (await rawText(page)).replace("|", "");
        await click(page, "Apply");
        await waitStatus(page, "applied");
        assert.equal((await saved(page, "random.xml")).replaceAll("\r\n", "\n"), typed);
        await page.close();
      });

      await t.step("a broken file", async () => {
        const broken = "<r>\n  <a>1</r>\n";
        const mended = "<r>\n  <a>1</a></r>\n";
        const page = await visit(browser);
        const path = await onDisk("bad.xml", broken);
        await open(page, path);
        const main = "main:not([hidden])";
        await page.waitForSelector(`${main} [role=region]`);
        assert.equal(
          await text(page, main),
          "bad.xml is not well-formed1 error and the proposed changes" +
            "✖2:3<a> has no end tag-2  <a>1</r>+2  <a>1</a></r>DeclineAccept",
        );
        // Nothing else answers it.
        await press(page, "Enter", "x", "z", "/");
        await chord(page, "Control", "s");
        await waitStatus(page, "accept or decline the changes first");
        assert(await isOff(page, "Save"));
        await press(page, "a");
        assert.deepEqual(await rows(page), ["*▾<r>", "▸<a>"]);
        assert.match(await page.title(), /^●/);
        assert(await isOff(page, "Undo"));
        assert.equal(await saved(page, "bad.xml"), mended);

        // Declined, it is mended by hand. Another file can be opened instead.
        await open(page, path);
        await page.waitForSelector(`${main} [role=region]`);
        await open(page, path);
        await page.waitForSelector(`${main} [role=region]`);
        await click(page, "Decline");
        assert.equal(await rawText(page), "<r>\n  |<a>1</r>\n");
        await waitStatus(page, "<a> has no end tag");
        assert.equal(await page.$eval("[data-mark]", (line) => line.textContent), "  <a>1</r>");
        assert.equal(await page.$eval("nav", (nav) => nav.checkVisibility()), false);
        await press(page, "Escape");
        await waitStatus(page, "there is no tree yet");
        await press(page, "ArrowRight", "ArrowRight", "ArrowRight", "ArrowRight");
        await page.keyboard.type("2</a>");
        await press(page, "Escape", "Enter");
        assert.deepEqual(await rows(page), ["*▾<r>", "▸<a>"]);
        assert.equal(await saved(page, "bad.xml"), broken.replace("1", "12</a>"));

        // Typed with an error: declined, all is still there; accepted, it is saved.
        await press(page, "x", "End");
        await page.keyboard.type("<i>");
        await chord(page, COMMAND, "s");
        assert.match((await text(page, main))!, /^the text is not well-formed/);
        await chord(page, COMMAND, "o");
        await waitStatus(page, "accept or decline the changes first");
        await press(page, "Escape");
        assert.match(await rawText(page), /<\/a><i><\/r>|<i>/);
        await click(page, "Save");
        await click(page, "Accept");
        assert.match(new TextDecoder().decode(await downloaded("bad.xml")), /<i>.*<\/i>/s);
        assert(await page.$(".cm-content"));
        await page.close();
      });

      await t.step("what cannot be opened", async () => {
        const page = await visit(browser);
        // Nothing can be proposed: it opens as text.
        await open(page, await onDisk("empty.xml", " "));
        await waitStatus(page, "missing root element");
        assert.equal(await page.title(), "empty.xml — tagy");
        await page.reload();
        await page.waitForSelector("text/Try an example");
        await open(page, await onDisk("latin.xml", new Uint8Array([60, 114, 62, 233, 60, 47, 114, 62])));
        await waitStatus(page, "not a UTF-8 file");
        await open(page, await onDisk("a.txt", "<r/>"));
        await waitStatus(page, "only XML, HTML and Markdown files");
        // The start page is still there.
        await click(page, "Try an example");
        await waitStatus(page, "opened example.xml");
        await open(page, `${folder}/a.txt`);
        await waitStatus(page, "a.txt was not opened");
        assert.equal(await page.title(), "example.xml — tagy");
        await page.close();
      });

      await t.step("a failure is told", async () => {
        const page = await visit(browser, true);
        await open(page, await onDisk("one.xml", "<r><a/><b/></r>"));
        await waitStatus(page, "opened");
        await press(page, "End", "d");
        // Inside the page's own code: a browser hides the errors of any other.
        await page.evaluate(() => {
          const real = Object.getOwnPropertyDescriptor(Element.prototype, "replaceChildren")!;
          Object.defineProperty(Element.prototype, "replaceChildren", {
            configurable: true,
            get: () => void Object.defineProperty(Element.prototype, "replaceChildren", real),
          });
        });
        await press(page, "ArrowUp");
        await page.waitForSelector("dialog");
        // Keys on their way elsewhere do not answer it.
        await press(page, "Enter", "Escape", " ");
        assert.match((await text(page, "dialog"))!, /tagy has stopped.*replaceChildren is not a function/);
        await click(page, "Save a copy");
        assert.deepEqual(await downloaded("one.xml"), encode("<r><a/></r>"));
        await Promise.all([page.waitForNavigation(), click(page, "Reload")]);
        await page.waitForSelector("text/Try an example");

        // A file that does not come, at the first `times` loads of the page; how many loads there were.
        const without = async (broken: RegExp, times: number, told: () => Promise<unknown>) => {
          await forget(page);
          await page.setRequestInterception(true);
          let loads = 0;
          const refuse = (request: HTTPRequest) => {
            if (request.isNavigationRequest()) loads++;
            return loads <= times && broken.test(request.url())
              ? request.respond({ status: 404, body: "" })
              : request.continue();
          };
          page.on("request", refuse);
          await page.goto(url);
          await told();
          page.off("request", refuse);
          await page.setRequestInterception(false);
          return loads;
        };
        const told = () =>
          page.waitForFunction(() => {
            const failed = document.getElementById("failed");
            return document.querySelector("dialog")?.textContent?.includes("tagy has stopped") ||
              (failed && !failed.hidden);
          });
        await without(/\/tagy_ffi-\w+\.wasm$/, Infinity, told);
        // The script is asked for again: once is enough here, and after 3 more times the page gives up.
        const script = /\/app-\w+\.js$/;
        const came = () => page.waitForSelector("text/Try an example");
        assert.equal(await without(script, 1, came), 2);
        // The count starts again once the script has run.
        await page.waitForFunction(() => sessionStorage.getItem("retries") === null);
        assert.equal(await without(script, Infinity, told), 4);
        await page.close();
      });

      await t.step("nothing is sent to another server", async () => {
        const asked: string[] = [];
        const other = Deno.serve({ port: 0, hostname: "127.0.0.1", onListen: () => {} }, (request) => {
          asked.push(new URL(request.url).pathname);
          return new Response("", { headers: { "access-control-allow-origin": "*" } });
        });
        const address = `http://127.0.0.1:${other.addr.port}/`;
        await (await fetch(`${address}works`)).text();
        // Firefox tells what it refused as an error.
        const page = await visit(browser, true);
        const fetched = await page.evaluate(async (address) => {
          const image = new Image();
          const failed = new Promise((resolve) => image.onerror = resolve);
          image.src = `${address}image`;
          await failed;
          navigator.sendBeacon(`${address}beacon`, "x");
          const answers = (url: string) => fetch(url, { method: "POST", body: "x" }).then(() => true, () => false);
          return [await answers(`${address}fetch`), await answers(location.href)];
        }, address);
        assert.deepEqual(fetched, [false, true]);
        assert.deepEqual(asked, ["/works"]);
        await page.close();
        await other.shutdown();
      });

      await t.step("which build this is", async () => {
        const args = ["log", "-1", "--abbrev=7", "--format=%cs · %h"];
        const { stdout } = await new Deno.Command("git", { args }).output();
        const page = await visit(browser);
        await click(page, "Try an example");
        await waitStatus(page, "opened");
        for (const [language, source] of [["English", "Source code"], ["中文", "原始碼"]]) {
          await click(page, "?");
          await click(page, language);
          const link = await page.$eval("dialog a", (link) => [link.textContent, (link as HTMLAnchorElement).href]);
          assert.deepEqual(link, [source, "https://github.com/superyngo/tagy"]);
          const build = await text(page, "dialog a + div");
          assert.equal(build!.replace(/\+$/, ""), new TextDecoder().decode(stdout).trim());
          await press(page, "Escape");
        }
        await page.evaluate(() => localStorage.clear());
        await page.close();
      });

      await t.step("a Node 1,000 levels deep", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("deep.xml", `${"<a>".repeat(999)}<last/>${"</a>".repeat(999)}`));
        await waitStatus(page, "opened deep.xml");
        await press(page, "/");
        await page.keyboard.type("last");
        await press(page, "Enter");
        assert.equal(await selected(page), "<last>");
        assert.equal(await text(page, "nav"), "a›…›a›a›a›a›last");
        const seen = await page.$eval("[aria-selected=true] .font-mono", (label) => {
          const [box, tree] = [label.getBoundingClientRect(), label.closest("[role=tree]")!.getBoundingClientRect()];
          return box.left >= tree.left && box.right <= tree.right;
        });
        assert(seen);
        await page.close();
      });

      await t.step("1,000,000 rows to the end", async () => {
        const page = await visit(browser);
        const many = `<r>${"<a/>\n".repeat(999_999)}<last/></r>`;
        await open(page, await onDisk("many.xml", many));
        await waitStatus(page, "opened many.xml");
        const tree = (await page.$("[role=tree]"))!;
        await tree.evaluate((tree) => tree.scrollTop = tree.scrollHeight);
        await page.waitForFunction(() => document.querySelector("[role=tree]")?.textContent?.includes("<last>"));
        assert.equal((await rows(page)).at(-1), "<last>");
        // They are really drawn, not only in the page.
        const box = (await (await page.$('xpath/.//*[@role="treeitem"][contains(., "last")]'))!.boundingBox())!;
        await page.mouse.click(box.x + 100, box.y + 10);
        assert.equal(await selected(page), "<last>");
        await press(page, "Home");
        assert.equal((await rows(page))[0], "*▾<r>");
        await press(page, "End", "PageUp", "PageDown", "PageDown");
        assert.equal((await rows(page)).at(-1), "*<last>");
        // Halfway, by the scroll bar and by single steps.
        await tree.evaluate((tree) => tree.scrollTop = tree.scrollHeight / 2);
        await new Promise((resolve) => setTimeout(resolve, 200));
        assert((await rows(page)).length > 15);
        await page.mouse.click(300, 300);
        const middle = await rows(page);
        const at = middle.findIndex((row) => row.startsWith("*"));
        assert(at > 0);
        await press(page, "ArrowDown", "ArrowDown");
        assert.equal((await rows(page)).findIndex((row) => row.startsWith("*")), at + 2);
        await page.close();
      });

      await withoutNetwork(t, browser);
      if (name === "chrome") await chromeOnly(t, browser);
      const other = await launch(name, downloads, "ja,zh-TW,en");
      try {
        await inChinese(t, other);
      } finally {
        await other.close();
      }
      assert.deepEqual(errors, []);
    } finally {
      await browser.close();
    }
  });
}

/** All that is seen or read aloud, but for what is in the document. */
const words = (page: Page) =>
  page.evaluate(() => {
    const seen = document.body.innerText;
    const said = [...document.querySelectorAll("[aria-label], [title], [placeholder]")].filter((element) =>
      element.checkVisibility()
    ).flatMap((element) => ["aria-label", "title", "placeholder"].map((name) => element.getAttribute(name) ?? ""));
    return [seen, ...said].join("\n");
  });

async function inChinese(t: Deno.TestContext, browser: Browser): Promise<void> {
  const start = async () => {
    const page = await browser.newPage();
    page.on("pageerror", (error) => errors.push(error));
    await page.goto(url);
    return page;
  };
  const isHere = (page: Page, text: string) => page.waitForSelector(`text/${text}`);
  const pick = async (page: Page, label: string) => {
    await click(page, "?");
    await click(page, label);
  };

  /** The editor puts it back a moment after it has the focus again. */
  const caret = (page: Page) => page.waitForFunction(() => getSelection()?.focusNode?.nodeName === "#text");

  await t.step("in Chinese, as the browser is", async () => {
    const page = await start();
    await isHere(page, "試用範例");
    assert.equal(await page.evaluate(() => document.documentElement.lang), "zh-TW");
    assert.doesNotMatch(await words(page), /\b(?!XML|HTML|Markdown)[a-z]{2,}/i);
    await click(page, "試用範例");
    await waitStatus(page, "已開啟 example.xml");
    // Every word left is markup, a name or a key.
    const left = async () => [...new Set((await words(page)).match(/[a-z]{2,}/gi))].sort();
    const inFile = "CDATA USD TWD UTF book catalog currency empty encoding en example first id is lang markup notes " +
      "inside price print raw small title version xml zh";
    const known = new Set([...inFile.split(" "), "Example", "esc"]);
    assert.deepEqual((await left()).filter((word) => !known.has(word)), []);

    // The words of the list, too.
    await press(page, "p");
    await waitStatus(page, "沒有問題");
    await click(page, "整理");
    await waitStatus(page, "沒有需要整理的地方");
    assert.equal(await text(page, "[role=status]"), "沒有需要整理的地方");
    await clickRow(page, "small");
    assert.equal(await text(page, "nav"), "註解");
    await clickRow(page, "<catalog>");
    await press(page, "d");
    await waitStatus(page, "根元素");
    await clickRow(page, "b1");
    await press(page, "a");
    await type(page, "<n");
    await click(page, "插入");
    assert.match((await text(page, "[role=alert]"))!, /[一-龥]/);
    // Refused, it stays, and so the Keys window does not open.
    await click(page, "?");
    assert.equal(await page.$("dialog"), null);
    assert.equal(await page.$eval("textarea", (area) => area.value), "<n");
    await click(page, "取消");
    await page.close();
  });

  await t.step("another language while typing loses nothing", async () => {
    const page = await start();
    await isHere(page, "試用範例");
    await open(page, await onDisk("both.xml", "<r>\n  <a>1</r>\n"));
    await isHere(page, "both.xml 語法有誤");
    await isHere(page, "<a> 沒有結束標籤");
    await pick(page, "English");
    await click(page, "Close");
    await isHere(page, "both.xml is not well-formed");
    await isHere(page, "<a> has no end tag");
    await pick(page, "中文");
    await press(page, "Escape");
    await click(page, "拒絕");
    await waitStatus(page, "<a> 沒有結束標籤");
    await pick(page, "English");
    await press(page, "Escape");
    await waitStatus(page, "<a> has no end tag");
    assert.equal(await page.$eval("[data-mark]", (line) => line.getAttribute("title")), "<a> has no end tag");
    assert.equal(await page.$eval(".cm-content", (content) => content.getAttribute("aria-label")), "Raw pane");
    await pick(page, "中文");
    await press(page, "Escape");
    await caret(page);
    await press(page, "ArrowRight", "ArrowRight");
    await page.keyboard.type("bc");
    const typed = "<r>\n  <abc|>1</r>\n";
    assert.equal(await rawText(page), typed);
    await pick(page, "English");
    // The keys: the arrows choose, and only one of the two is in the way of Tab.
    assert.equal(await page.evaluate(() => document.activeElement!.textContent), "English");
    await press(page, "ArrowRight");
    await isHere(page, "移動；在詳細資料裡是選擇一行");
    await press(page, "ArrowLeft");
    await isHere(page, "move; in the Detail panel, choose a line");
    await press(page, "?");
    assert.equal(await page.$("dialog"), null);
    await caret(page);
    assert.equal(await rawText(page), typed);
    await page.keyboard.type("d");
    assert.equal(await rawText(page), typed.replace("|", "d|"));
    await click(page, "Undo");
    assert.equal(await rawText(page), "<r>\n  <a|>1</r>\n", "one step, as without the change of language");
    await page.close();
  });

  await t.step("the language chosen is remembered", async () => {
    const page = await start();
    await isHere(page, "Try an example");
    await click(page, "Try an example");
    await waitStatus(page, "opened");
    await press(page, "/");
    await page.keyboard.type("book");
    await pick(page, "中文");
    await press(page, "Escape");
    assert.equal(await page.$eval("[role=search] input", (input) => (input as HTMLInputElement).value), "book");
    assert.equal(await page.$eval("[role=search] input", (input) => input.getAttribute("placeholder")), "搜尋");
    await page.reload();
    await isHere(page, "試用範例");
    await page.close();
  });
}

/** The build with a mark in its script and its own names, as a later one has. */
async function laterBuild(mark: string, missing?: string): Promise<URL> {
  const from = new URL("../dist/", import.meta.url);
  const to = new URL(`file://${await Deno.makeTempDir({ dir: folder })}/`);
  const names = [...Deno.readDirSync(from)].map(({ name }) => name);
  const script = names.find((name) => /^app-\w+\.js$/.test(name))!;
  for (const name of names) await Deno.copyFile(new URL(name, from), new URL(name, to));
  await Deno.remove(new URL(script, to));
  const code = await Deno.readTextFile(new URL(script, from));
  await Deno.writeTextFile(new URL(`app-${mark}.js`, to), `document.documentElement.dataset.build="${mark}";${code}`);
  for (const name of ["index.html", "sw.js"]) {
    const text = await Deno.readTextFile(new URL(name, from));
    assert(text.includes(script));
    await Deno.writeTextFile(new URL(name, to), text.replaceAll(script, `app-${mark}.js`));
  }
  const worker = await Deno.readTextFile(new URL("sw.js", to));
  assert.match(worker, /"[0-9a-f]{8}"/);
  await Deno.writeTextFile(new URL("sw.js", to), worker.replace(/"[0-9a-f]{8}"/, `"${mark}"`));
  if (missing) await Deno.remove(new URL(names.find((name) => name.endsWith(missing))!, to));
  return to;
}

async function withoutNetwork(t: Deno.TestContext, browser: Browser): Promise<void> {
  let server = serve(0, "127.0.0.1");
  const { port } = server.addr;
  const change = async (dist?: URL) => {
    await server.shutdown();
    server = serve(port, "127.0.0.1", dist);
  };
  const enter = async () => {
    const page = await browser.newPage();
    page.on("pageerror", (error) => errors.push(error));
    await page.goto(`http://127.0.0.1:${port}/`);
    await page.waitForSelector("text/Try an example");
    return page;
  };
  const build = (page: Page) => page.evaluate(() => document.documentElement.dataset.build ?? "first");
  /** Until the caches are only this one, and its worker is at work. */
  const isKept = (page: Page, mark = "") =>
    page.waitForFunction(
      async (mark) => {
        const names = await caches.keys();
        const { active, installing } = await navigator.serviceWorker.ready;
        return names.length === 1 && names[0].endsWith(mark) && active?.state === "activated" && !installing;
      },
      { timeout: 10_000 },
      mark,
    );

  await t.step("without a network", async () => {
    const first = await enter();
    await isKept(first);
    await first.close();
    await server.shutdown();
    await assert.rejects(fetch(`http://127.0.0.1:${port}/`));
    const page = await enter();
    await open(page, await onDisk("offline.xml", "<r><a/><b/></r>"));
    await waitStatus(page, "opened offline.xml");
    await press(page, "End", "d");
    assert.equal(await saved(page, "offline.xml"), "<r><a/></r>");
    const svg = '<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">';
    await open(page, await onDisk("offline.svg", `${svg}\n<svg xmlns="http://www.w3.org/2000/svg"><center/></svg>`));
    await waitStatus(page, "opened offline.svg");
    await press(page, "p");
    assert.equal(await text(page, "[data-problems] [aria-selected=true]"), "✖<center> is not declared in the DTD");
    await page.close();
    server = serve(port, "127.0.0.1");
  });

  await t.step("a later build comes at the next opening, and never into an open page", async () => {
    const old = await enter();
    await isKept(old);
    await open(old, await onDisk("kept.xml", "<r><a/><b/></r>"));
    await waitStatus(old, "opened");
    await press(old, "End", "d");
    await change(await laterBuild("second"));
    const next = await enter();
    assert.equal(await build(next), "second");
    await isKept(next, "second");
    assert.equal(await build(old), "first");
    await old.bringToFront();
    assert.equal(await saved(old, "kept.xml"), "<r><a/></r>");
    await old.close();
    await next.close();

    // One without all of its files is not kept: the one before still is.
    await change(await laterBuild("third", ".svg"));
    const third = await enter();
    assert.equal(await build(third), "third");
    await third.evaluate(async () => {
      const { installing } = await (await navigator.serviceWorker.ready).update().catch(() => ({ installing: null }));
      if (!installing || installing.state === "redundant") return;
      await new Promise((resolve) => {
        installing.onstatechange = () => installing.state === "redundant" && resolve(null);
      });
    });
    await isKept(third, "second");
    await third.close();
    await server.shutdown();
    const page = await enter();
    assert.equal(await build(page), "second");
    await page.close();
  });

  await t.step("a server that does not answer", async () => {
    const silent = Deno.listen({ port, hostname: "127.0.0.1" });
    const asked: Deno.Conn[] = [];
    const listening = (async () => {
      for await (const connection of silent) asked.push(connection);
    })();
    const started = performance.now();
    const page = await enter();
    const took = performance.now() - started;
    assert(asked.length > 0 && took > 2900 && took < 10_000, `${asked.length} asked, ${took} ms`);
    assert.equal(await build(page), "second");
    await page.close();
    silent.close();
    for (const connection of asked) connection.close();
    await listening;
  });
}

async function chromeOnly(t: Deno.TestContext, browser: Browser): Promise<void> {
  await t.step("writing the file itself", async () => {
    const page = await visit(browser);
    // The browser's window for choosing a file cannot be driven. The rest is real: a handle, its
    // file, and writing it, in the page's own storage.
    await page.evaluate(async () => {
      const root = await navigator.storage.getDirectory();
      const handle = await root.getFileHandle("real.xml", { create: true });
      const writable = await handle.createWritable();
      await writable.write("<r><a/><b/><c/></r>");
      await writable.close();
      Object.assign(globalThis, { showOpenFilePicker: () => Promise.resolve([handle]), handle });
    });
    const content = () =>
      page.evaluate(async () =>
        (await (globalThis as unknown as { handle: FileSystemFileHandle }).handle.getFile()).text()
      );
    await click(page, "Open a file");
    await waitStatus(page, "opened real.xml");
    await press(page, "End", "d");
    await chord(page, "Control", "s");
    await waitStatus(page, "saved");
    assert.equal(await content(), "<r><a/><b/></r>");
    await press(page, "d");
    await click(page, "Save");
    await waitStatus(page, "saved");
    assert.equal(await content(), "<r><a/></r>");

    await page.evaluate(async () => {
      const writable = await (globalThis as unknown as { handle: FileSystemFileHandle }).handle.createWritable();
      await writable.write("<other/>");
      await writable.close();
    });
    await press(page, "z", "w");
    await page.waitForSelector("dialog");
    await press(page, "Escape");
    assert.equal(await content(), "<other/>");
    assert(!await isOff(page, "Save"));
    await press(page, "w");
    await page.waitForSelector("dialog");
    await press(page, "Enter");
    await waitStatus(page, "saved");
    assert.equal(await content(), "<r><a/><b/></r>");

    // The browser says no: the changes stay, and a copy can be saved.
    await press(page, "d");
    await page.evaluate(() => {
      (globalThis as unknown as { handle: { requestPermission: unknown } }).handle.requestPermission = () =>
        Promise.resolve("denied");
    });
    await press(page, "w");
    await page.waitForSelector("dialog");
    await press(page, "Enter");
    assert.deepEqual(await downloaded("real.xml"), encode("<r><a/></r>"));
    assert(!await isOff(page, "Save"));
    await page.close();
  });

  await t.step("the installed page, started with a file", async () => {
    const page = await browser.newPage();
    const client = await page.createCDPSession();
    // The file manager cannot be driven. What the browser gives the page is the same: a handle, before
    // the page asks for it.
    await page.evaluateOnNewDocument(() => {
      Object.defineProperty(globalThis, "launchQueue", {
        value: {
          setConsumer: async (take: (launch: { files: FileSystemFileHandle[] }) => void) => {
            const root = await navigator.storage.getDirectory();
            const handle = await root.getFileHandle("started.xml", { create: true });
            const writable = await handle.createWritable();
            await writable.write("<r><a/><b/></r>");
            await writable.close();
            Object.assign(globalThis, { handle });
            take({ files: [handle] });
          },
        },
      });
    });
    await page.goto(url);
    await waitStatus(page, "opened started.xml");
    await press(page, "End", "d", "w");
    await waitStatus(page, "saved");
    const content = await page.evaluate(async () =>
      (await (globalThis as unknown as { handle: FileSystemFileHandle }).handle.getFile()).text()
    );
    assert.equal(content, "<r><a/></r>");

    const { errors: complaints, data } = await client.send("Page.getAppManifest");
    assert.deepEqual(complaints, []);
    assert.match(
      data!,
      /"file_handlers".*"\.xml","\.svg".*"text\/html":\["\.html","\.htm"\],"text\/markdown":\["\.md","\.markdown"\]/,
    );
    const { installabilityErrors } = await client.send("Page.getInstallabilityErrors");
    assert.deepEqual(installabilityErrors, []);
    await page.close();
  });

  await t.step("searching with an input method", async () => {
    const page = await visit(browser);
    await click(page, "Try an example");
    await waitStatus(page, "opened");
    await press(page, "/");
    const client = await page.createCDPSession();
    const count = () => text(page, "[role=search]");
    await client.send("Input.imeSetComposition", { text: "ㄈㄢ", selectionStart: 2, selectionEnd: 2 });
    assert.match((await count())!, /^0\/0/);
    await client.send("Input.insertText", { text: "範例" });
    assert.match((await count())!, /^0\/1/);
    await press(page, "Enter");
    assert.equal(await selected(page), "範例");
    await page.close();
  });

  await t.step("typing in the text with an input method", async () => {
    const page = await visit(browser);
    await open(page, await onDisk("method.xml", "<r>\n<a/></r>"));
    await waitStatus(page, "opened");
    await press(page, "x", "ArrowDown", "ArrowRight", "ArrowRight", "ArrowRight", "ArrowRight");
    const client = await page.createCDPSession();
    for (const text of ["ㄈ", "ㄈㄢ", "ㄈㄢˋ"]) {
      await client.send("Input.imeSetComposition", { text, selectionStart: text.length, selectionEnd: text.length });
    }
    await client.send("Input.insertText", { text: "範" });
    await page.keyboard.type("!");
    assert.equal(await rawText(page), "<r>\n<a/>範!|</r>");
    assert.equal(await text(page, "[role=status]"), "");
    // Given up, nothing is left of it.
    await client.send("Input.imeSetComposition", { text: "ㄌ", selectionStart: 1, selectionEnd: 1 });
    await client.send("Input.imeSetComposition", { text: "", selectionStart: 0, selectionEnd: 0 });
    assert.equal(await rawText(page), "<r>\n<a/>範!|</r>");
    await click(page, "Apply");
    assert.equal(await saved(page, "method.xml"), "<r>\n<a/>範!</r>");
    await page.close();
  });

  await t.step("a dropped file", async () => {
    const page = await visit(browser);
    const path = await onDisk("dropped.svg", "<dropped/>");
    const client = await page.createCDPSession();
    const data = { items: [], files: [path], dragOperationsMask: 1 };
    for (const type of ["dragEnter", "dragOver"] as const) {
      await client.send("Input.dispatchDragEvent", { type, x: 300, y: 300, data });
    }
    assert(await page.$eval("xpath/.//*[.='Drop to open']", (element) => (element as HTMLElement).offsetWidth > 0));
    await client.send("Input.dispatchDragEvent", { type: "drop", x: 300, y: 300, data });
    await waitStatus(page, "opened dropped.svg");
    assert.deepEqual(await rows(page), ["*<dropped>"]);
    await page.close();
  });
}

Deno.test.afterAll(() => server.shutdown());
