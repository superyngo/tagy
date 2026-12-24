// The built page in the installed Chrome and Firefox, with real keys and clicks.

import assert from "node:assert/strict";
import puppeteer, { type Browser, type ElementHandle, type Page } from "puppeteer-core";
import { serve } from "../serve.ts";

const BROWSERS = {
  chrome: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  firefox: "/Applications/Firefox.app/Contents/MacOS/firefox",
};
type Name = keyof typeof BROWSERS;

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

async function launch(name: Name): Promise<Browser> {
  return await puppeteer.launch({
    browser: name,
    executablePath: BROWSERS[name],
    headless: true,
    defaultViewport: { width: 1000, height: 600 },
    extraPrefsFirefox: {
      "browser.download.dir": downloads,
      "browser.download.folderList": 2,
      "browser.download.useDownloadDir": true,
    },
    ...(name === "chrome" ? { downloadBehavior: { policy: "allow", downloadPath: downloads } } : {}),
  });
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

const waitStatus = (page: Page, text: string) =>
  page.waitForFunction(
    (text) => document.querySelector("[role=status]")?.textContent?.includes(text),
    { timeout: 20_000 },
    text,
  );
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
async function chord(page: Page, modifier: "Control" | "Shift", key: string): Promise<void> {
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
  if (await page.$("dialog")) await press(page, "Enter");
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
    const browser = await launch(name);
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
          ["<b", "t", "Wrap", LINES.replace("<b>t</b>", "<w><b>t</b></w>"), enter("w")],
          ["<b", "T", "Unwrap", LINES.replace("<b>t</b>", "t")],
          ["<b", "r", "Turn into", LINES.replace("<b>t</b>", "<!--<b>t</b>-->")],
          ["<b", "K", "Move up", "<r>\n  <b>t</b>\n  <a x='1'/>\n  <!--c-->\n</r>\n"],
          ["<a", "J", "Move down", "<r>\n  <b>t</b>\n  <a x='1'/>\n  <!--c-->\n</r>\n"],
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
          const copied = send("copy");
          send("paste", "<other/>");
          return copied;
        });
        assert.equal(given, "<a x='1'/>");
        assert.equal(await page.$eval("textarea", (area) => area.value), "<other/>");
        await press(page, "Enter");
        assert.equal(await saved(page, "copy.xml"), LINES.replace("/>\n", "/>\n  <other/>\n"));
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

      await t.step("what cannot be opened", async () => {
        const page = await visit(browser);
        await open(page, await onDisk("bad.xml", "<r>\n<b></r>"));
        await waitStatus(page, "bad.xml was not opened: line 2: <b> has no end tag");
        await open(page, await onDisk("empty.xml", " "));
        await waitStatus(page, "line 1: missing root element");
        await open(page, await onDisk("latin.xml", new Uint8Array([60, 114, 62, 233, 60, 47, 114, 62])));
        await waitStatus(page, "not a UTF-8 file");
        await open(page, await onDisk("a.txt", "<r/>"));
        await waitStatus(page, "only .xml files");
        // The start page is still there.
        await click(page, "Try an example");
        await waitStatus(page, "opened example.xml");
        await open(page, `${folder}/bad.xml`);
        await waitStatus(page, "bad.xml was not opened");
        assert.equal(await page.title(), "example.xml — tagy");
        await page.close();
      });

      await t.step("a failure is told", async () => {
        const page = await visit(browser, true);
        await open(page, await onDisk("one.xml", "<r><a/><b/></r>"));
        await waitStatus(page, "opened");
        await press(page, "End", "d");
        await page.evaluate(() => {
          // As code of the page itself: a browser hides the errors of any other.
          const script = document.createElement("script");
          script.textContent = 'setTimeout(() => { throw new Error("Out of memory"); })';
          document.head.append(script);
        });
        await page.waitForSelector("dialog");
        // Keys on their way elsewhere do not answer it.
        await press(page, "Enter", "Escape", " ");
        assert.match((await text(page, "dialog"))!, /tagy has stoppedOut of memory\./);
        await click(page, "Save a copy");
        assert.deepEqual(await downloaded("one.xml"), encode("<r><a/></r>"));
        await Promise.all([page.waitForNavigation(), click(page, "Reload")]);
        await page.waitForSelector("text/Try an example");

        for (const broken of ["tagy_ffi_bg.wasm", "app.js"]) {
          await page.setRequestInterception(true);
          const refuse = (request: import("puppeteer-core").HTTPRequest) =>
            request.url().endsWith(broken) ? request.respond({ status: 404, body: "" }) : request.continue();
          page.on("request", refuse);
          await page.goto(url);
          await page.waitForFunction(() => {
            const failed = document.getElementById("failed");
            return document.querySelector("dialog")?.textContent?.includes("tagy has stopped") ||
              (failed && !failed.hidden);
          });
          page.off("request", refuse);
          await page.setRequestInterception(false);
        }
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

      if (name === "chrome") await chromeOnly(t, browser);
      assert.deepEqual(errors, []);
    } finally {
      await browser.close();
    }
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

  await t.step("a dropped file", async () => {
    const page = await visit(browser);
    const path = await onDisk("dropped.xml", "<dropped/>");
    const client = await page.createCDPSession();
    const data = { items: [], files: [path], dragOperationsMask: 1 };
    for (const type of ["dragEnter", "dragOver"] as const) {
      await client.send("Input.dispatchDragEvent", { type, x: 300, y: 300, data });
    }
    assert(await page.$eval("xpath/.//*[.='Drop to open']", (element) => (element as HTMLElement).offsetWidth > 0));
    await client.send("Input.dispatchDragEvent", { type: "drop", x: 300, y: 300, data });
    await waitStatus(page, "opened dropped.xml");
    assert.deepEqual(await rows(page), ["*<dropped>"]);
    await page.close();
  });
}

Deno.test.afterAll(() => server.shutdown());
