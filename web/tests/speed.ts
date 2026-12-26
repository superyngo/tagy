// How long the page takes with a 10 MB file, from the key or click to the drawn window, in the installed
// Chrome and Firefox. Fails when a goal of the spec is missed. Needs an idle machine.

import type { Page } from "puppeteer-core";
import { serve } from "../serve.ts";
import { BROWSERS, launch, type Name } from "./browsers.ts";

const OPENING = 3000;
const ACTION = 50;
/** An edit of the whole file parses all of it. */
const WHOLE = 1000;
const TIMES = 9;

let content = "<catalog>\n";
let books = 0;
while (content.length < 10_000_000) {
  content += `  <book id="b${books++}" lang="en">\n    <title>Example 範例</title>\n    <price>10.00</price>\n` +
    "    <empty/>\n  </book>\n";
}
content += "</catalog>\n";
const middle = `"b${Math.floor(books / 2)}"`;

/** 10 MB with one mistake: without any, there is no list to open. */
function valid(before: string, entry: string, after: string): string {
  let text = `${before}<wrong/>\n`;
  for (let at = 0; text.length < 10_000_000; at++) text += entry.replace("NNN", String(at));
  return text + after;
}
const VALIDATED = {
  plist: valid(
    '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n' +
      "<plist><array>",
    "<dict><key>name</key><string>text</string><key>n</key><integer>1</integer></dict>\n",
    "</array></plist>",
  ),
  SVG: valid(
    '<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">\n<svg>',
    "<g><rect id='nNNN' x='1' y='2' width='3' height='4' fill='red'/><path d='M0 0L1 1'/></g>\n",
    "</svg>",
  ),
};

/** 10 MB of HTML: tags without an end tag, inline tags that touch, and on every line something to format. */
const sections: string[] = [];
for (let length = 0; length < 10_000_000; length += sections.at(-1)!.length) {
  const id = `s${sections.length}`;
  sections.push(
    `<section id="${id}" class=card><h2>Title 範例</h2>\n<p>A <b>bold</b><i>word</i><br>and <a href="#${id}">a link</a>\n` +
      "<ul><li>one<li>two</ul><img src=a.png alt></section>\n",
  );
}
// Tags with a fix, more than are used up here.
const html = `<!DOCTYPE html>\n<html><head><title>Big</title></head><body>\n${"<DIV>a</div>\n".repeat(50)}` +
  `${sections.join("")}</body></html>\n`;

/** 10 MB of Markdown, with about as many rows as the same length of real files: one for 20 letters. */
const parts: string[] = [];
for (let length = 0; length < 10_000_000; length += parts.at(-1)!.length) {
  const at = parts.length;
  parts.push(
    `# Part ${at} 範例\n\nSome *words* in a line of the length that people write, up to here,\n` +
      `and then goes on with [a link](#part-${at}-範例) to its own heading.\n\n` +
      // Headings with a fix, more than are used up here.
      `${at < 50 ? "###" : "##"} More\n\n- [ ] one\n- two\n  - three\n\n> four\n\n\`\`\`js\nfive()\n\`\`\`\n\n`,
  );
}
const markdown = parts.join("");

const server = serve(0, "127.0.0.1");
const downloads = await Deno.makeTempDir({ prefix: "tagy-web-speed-" });
let missed = false;

function report(label: string, times: number[], goal: number): void {
  times.sort((a, b) => a - b);
  const median = times[times.length >> 1];
  missed ||= median > goal;
  const [middle, worst] = [median, times.at(-1)!].map((time) => time.toFixed(0).padStart(5));
  console.log(`  ${label.padEnd(34)}${middle}${worst}${median > goal ? "  MISSED" : ""}`);
}

for (const name of Object.keys(BROWSERS) as Name[]) {
  const browser = await launch(name, downloads);
  const page = await browser.newPage();
  await page.goto(`http://127.0.0.1:${server.addr.port}/`);
  await page.waitForSelector("text/Try an example");
  console.log(`${name} ${await browser.version()}, ${content.length} characters: median, worst (ms)`);

  const opening = await openIn(page, content);
  report("opening", [opening], OPENING);

  /** `keys`: the last one is timed. `text=…` types, `click=…` clicks a button. */
  const time = async (page: Page, keys: string[]): Promise<number> => {
    for (const key of keys.slice(0, -1)) await act(page, key);
    await page.evaluate(() => {
      const scope = globalThis as unknown as { drawn: Promise<number> };
      scope.drawn = new Promise((resolve) => {
        const begun = (event: Event) => {
          if (event instanceof KeyboardEvent && ["Control", "Meta", "Shift"].includes(event.key)) return;
          removeEventListener("keydown", begun, true);
          for (const type of ["click", "pointermove", "pointerup"]) removeEventListener(type, begun, true);
          const start = performance.now();
          requestAnimationFrame(() => setTimeout(() => resolve(performance.now() - start)));
        };
        addEventListener("keydown", begun, true);
        for (const type of ["click", "pointermove", "pointerup"]) addEventListener(type, begun, true);
      });
    });
    await act(page, keys.at(-1)!);
    return await page.evaluate(() => (globalThis as unknown as { drawn: Promise<number> }).drawn);
  };
  /** Each label with its keys, in turn, `TIMES` times. */
  const measure = async (steps: [label: string, ...keys: string[]][], goal = ACTION, on = page) => {
    const all = steps.map((): number[] => []);
    for (let i = 0; i < TIMES; i++) {
      for (const [index, [, ...keys]] of steps.entries()) all[index].push(await time(on, keys));
    }
    steps.forEach(([label], index) => report(label, all[index], goal));
  };

  await measure([["last row", "End"], ["page up", "PageUp"], ["first row", "Home"]]);
  await measure([["search, one more letter", "/", "text=b", "1"], ["end the search", "Escape", "Escape"]]);
  await act(page, "/");
  await act(page, `text=${middle}`);
  await act(page, "Enter");
  await measure([["filter on", "f"], ["filter off", "f"], ["hide comments", "C"], ["show comments", "C"]]);
  await act(page, "Escape");
  await measure([["next row", "ArrowDown"], ["row before", "ArrowUp"], ["close", "ArrowLeft"], ["open", "ArrowRight"]]);
  await measure([
    ["rename a tag", "Enter", "text=x", "Enter"],
    ["undo", "z"],
    ["redo", "y"],
    ["undo again", "z"],
    ["move up", "K"],
    ["move down", "J"],
    ["to a comment", "r"],
    ["and back", "r"],
    ["delete", "d"],
    ["undo the delete", "z"],
  ]);
  await measure([
    ["start a drag", "End", "press", "row=10"],
    ["drag over another row", "row=12"],
    ["drop, last to first", "scroll=top", "row=3", "release"],
    ["undo the drop", "z"],
    ["drop, first to last", "Home", "ArrowDown", "press", "row=5", "scroll=bottom", "row=12", "release"],
    ["undo that drop", "z"],
  ]);
  await measure([
    ["close all", "0"],
    ["open all", "9"],
    ["last row, all open", "End"],
    ["close a level", "2"],
    ["open a level", "0", "Home", "ArrowDown", "1"],
    ["delete, all open", "9", "End", "d"],
    ["undo, all open", "z"],
  ]);
  // Every child of the root.
  const all = ["9", "End", "2", "scroll=top", "shift-click=2"];
  await measure([["select all", ...all]]);
  const count = await page.$eval("[role=listbox]", (panel) => panel.textContent);
  if (count !== `${books} selected`) throw new Error(`not all: ${count}`);
  await measure([["one less", "Shift+ArrowDown"], ["copy all", ...all, "c"], ["cut all", "X"], ["undo", "z"]], WHOLE);
  await measure([["wrap all", ...all, "t", "text=w", "Enter"], ["undo", "z"]], WHOLE);
  await measure([
    ["show the text", "x"],
    ["a letter in the text", "End", "a"],
    ["undo in the text", "Meta+z"],
    ["redo in the text", "Meta+Shift+z"],
    ["delete it", "Backspace"],
    ["a space", "text= "],
    ["Apply", "click=Apply"],
    ["back to the tree", "Escape"],
  ]);
  // The same books, half of them on one line each.
  const other = await browser.newPage();
  await other.goto(`http://127.0.0.1:${server.addr.port}/`);
  await other.waitForSelector("text/Try an example");
  let line = 0;
  await openIn(other, content.replace(/<book[^]*?<\/book>/g, (book) => line++ % 2 ? book : book.replace(/\n */g, "")));
  await measure([["format one Node", "Home", "ArrowDown", "="], ["undo", "z"]], ACTION, other);
  await measure(
    [["format the document", "F"], ["nothing to format", "F"], ["undo", "z"], ["redo", "y"], ["undo", "z"]],
    WHOLE,
    other,
  );
  const told = await other.$eval("[role=status]", (status) => status.textContent);
  if (told) throw new Error(`not undone: ${told}`);
  await other.close();
  // The same books, each ID there twice.
  const twice = await browser.newPage();
  await twice.goto(`http://127.0.0.1:${server.addr.port}/`);
  await twice.waitForSelector("text/Try an example");
  await openIn(twice, content.replace(/"b(\d+)"/g, (_, number) => `"b${number >> 1}"`));
  await act(twice, "p");
  await act(twice, "Home");
  await measure(
    [
      ["next Problem", "ArrowDown"],
      ["last Problem", "End"],
      ["first Problem", "Home"],
      ["close the list", "Escape"],
      ["open the list", "p"],
      ["check first, then open it", "Escape", "J", "p"],
    ],
    ACTION,
    twice,
  );
  const listed = await twice.$eval("[data-problems]", (list) => list.textContent);
  if (!listed?.includes("(1 of 2)")) throw new Error(`no Problems: ${listed}`);
  await twice.close();
  // The check against a DTD comes before the list opens.
  for (const [kind, content] of Object.entries(VALIDATED)) {
    const on = await browser.newPage();
    await on.goto(`http://127.0.0.1:${server.addr.port}/`);
    await on.waitForSelector("text/Try an example");
    await openIn(on, content);
    await act(on, "p");
    const first = await on.$eval("[data-problems]", (list) => list.textContent);
    if (first !== "✖<wrong> is not declared in the DTD") throw new Error(`${kind}: ${first}`);
    await measure([[`${kind}: check, then open`, "Escape", "J", "p"]], ACTION, on);
    await on.close();
  }
  const on = await browser.newPage();
  await on.goto(`http://127.0.0.1:${server.addr.port}/`);
  await on.waitForSelector("text/Try an example");
  report("HTML: opening", [await openIn(on, html, "big.html")], OPENING);
  await measure([["HTML: check, then open", "Escape", "J", "p"], ["HTML: fix a Problem", "Home", "m"]], ACTION, on);
  await act(on, "Escape");
  await act(on, "/");
  await act(on, `text="s${sections.length >> 1}"`);
  for (const key of ["Enter", "Escape"]) await act(on, key);
  await measure(
    [
      ["HTML: rename a tag", "Enter", "text=x", "Enter"],
      ["HTML: undo", "z"],
      ["HTML: move up", "K"],
      ["HTML: move down", "J"],
      ["HTML: to a comment", "r"],
      ["HTML: and back", "r"],
      ["HTML: delete", "d"],
      ["HTML: undo the delete", "z"],
      ["HTML: format one Node", "="],
      ["HTML: undo the format", "z"],
    ],
    ACTION,
    on,
  );
  await measure([["HTML: format the document", "F"], ["HTML: undo that", "z"]], WHOLE, on);
  await measure(
    [
      ["HTML: show the text", "x"],
      ["HTML: a letter in the text", "End", "a"],
      ["HTML: Apply", "click=Apply"],
      ["HTML: back to the tree", "Escape"],
    ],
    ACTION,
    on,
  );
  await on.close();
  const noted = await browser.newPage();
  await noted.goto(`http://127.0.0.1:${server.addr.port}/`);
  await noted.waitForSelector("text/Try an example");
  report("Markdown: opening", [await openIn(noted, markdown, "big.md")], OPENING);
  await measure(
    [["Markdown: check, then open", "Escape", "J", "p"], ["Markdown: fix a Problem", "Home", "m"]],
    ACTION,
    noted,
  );
  await act(noted, "Escape");
  await act(noted, "/");
  await act(noted, `text=Part ${parts.length >> 1} `);
  for (const key of ["Enter", "Escape"]) await act(noted, key);
  await measure(
    [
      ["Markdown: change a text", "Enter", "text=x", "Enter"],
      ["Markdown: undo", "z"],
    ],
    ACTION,
    noted,
  );
  // From the text to its heading.
  await act(noted, "ArrowLeft");
  await measure(
    [
      ["Markdown: insert", "a", "text=y", "Enter"],
      ["Markdown: undo the insert", "z"],
      ["Markdown: move down", "J"],
      ["Markdown: move up", "K"],
      ["Markdown: to a comment", "r"],
      ["Markdown: and back", "r"],
      ["Markdown: delete", "d"],
      ["Markdown: undo the delete", "z"],
    ],
    ACTION,
    noted,
  );
  await noted.close();
  await browser.close();
}
await server.shutdown();
Deno.exit(missed ? 1 : 0);

/** Drops a file with `content` on the page: how long until its rows are there. */
function openIn(page: Page, content: string, name = "big.xml"): Promise<number> {
  return page.evaluate(
    async (content, name) => {
      const data = new DataTransfer();
      data.items.add(new File([content], name));
      const start = performance.now();
      document.body.dispatchEvent(new DragEvent("drop", { dataTransfer: data, bubbles: true, cancelable: true }));
      while (!document.querySelector("[role=treeitem]")) await new Promise(requestAnimationFrame);
      return performance.now() - start;
    },
    content,
    name,
  );
}

async function act(page: Page, key: string): Promise<void> {
  if (key.startsWith("text=")) {
    await page.keyboard.type(key.slice(5));
  } else if (key.startsWith("click=")) {
    await page.locator(`xpath/.//button[.="${key.slice(6)}"]`).click();
  } else if (key === "scroll=top") {
    await page.$eval("[role=tree]", (tree) => tree.scrollTop = 0);
    await page.waitForFunction(() => document.querySelector("[aria-level='1']"));
  } else if (key === "scroll=bottom") {
    await page.$eval("[role=tree]", (tree) => tree.scrollTop = tree.scrollHeight);
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve))));
  } else if (key === "press") {
    const { x, y } = (await (await page.$("[data-current]"))!.boundingBox())!;
    await page.mouse.move(x + 100, y + 10);
    await page.mouse.down();
  } else if (key.startsWith("row=")) {
    // Its upper edge: before that Node.
    const { x, y } = (await (await page.$("[role=tree]"))!.boundingBox())!;
    await page.mouse.move(x + 100, y + Number(key.slice(4)) * 20 + 2);
  } else if (key === "release") {
    if (!await page.$("[data-line]:not([hidden])")) throw new Error("no place to drop");
    await page.mouse.up();
  } else if (key.startsWith("shift-click=")) {
    await page.keyboard.down("Shift");
    // Not a handle taken before: a check can draw the rows again, and the locator takes the row anew.
    await page.locator(`[role=treeitem]:nth-child(${key.slice(12)})`).click();
    await page.keyboard.up("Shift");
  } else {
    const keys = key.split("+");
    for (const held of keys.slice(0, -1)) await page.keyboard.down(held as "Meta");
    await page.keyboard.press(keys.at(-1) as "Enter");
    for (const held of keys.slice(0, -1).reverse()) await page.keyboard.up(held as "Meta");
  }
}
