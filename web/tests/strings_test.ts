// Every text of the page is there in both languages. That none is missing, TypeScript checks.

import assert from "node:assert/strict";
import { KEYS, TEXTS } from "../src/strings.ts";

/** The names that stay as they are. */
const SAME = ["app", "cdata"];

Deno.test("every text is translated, with the same names in it", () => {
  const compare = (english: object, chinese: object, path = "") => {
    for (const [name, text] of Object.entries(english)) {
      const other = (chinese as Record<string, unknown>)[name];
      if (typeof text === "object") compare(text, other as object, `${name}.`);
      else if (typeof text === "function") {
        const given = name === "isLarge" ? ["NAME", 7_000_000] : ["NAME", "WHY"];
        const [one, two] = [text(...given), (other as typeof text)(...given)];
        assert.notEqual(one, two, name);
        for (const value of [...given.map(String), "7 MB"]) {
          assert.equal(two.includes(value), one.includes(value), name);
        }
      } else if (SAME.includes(path + name)) assert.equal(other, text);
      else assert.notEqual(other, text, path + name);
    }
  };
  compare(TEXTS.en, TEXTS["zh-TW"]);
  for (const each of KEYS) assert(each.en && /[一-龥]/.test(each["zh-TW"]), each.key);
});
