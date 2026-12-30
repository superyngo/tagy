// Drives the built core as the page does. Run with: deno task test

import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import { open, type Session, start } from "../src/core.ts";
import type { Intent, NodeId, Refusal, Snapshot, ViewRow } from "../src/types.ts";

const dist = new URL("../dist/", import.meta.url);
const core = [...Deno.readDirSync(dist)].find(({ name }) => name.endsWith(".wasm"))!;
await start(await Deno.readFile(new URL(core.name, dist)));

const encode = (text: string) => new TextEncoder().encode(text);
const load = (text: string) => open(encode(text), "a.xml");
const saved = (session: Session) => new TextDecoder("utf-8", { ignoreBOM: true }).decode(session.bytes());

/** Every answer of this file, to compare with types.ts at the end. */
const seen = new Map<string, Snapshot>();
function look(session: Session, from = 0, to = 100): Snapshot {
  const snapshot = session.snapshot(from, to);
  seen.set(JSON.stringify(snapshot), snapshot);
  return snapshot;
}
function rowId(session: Session, text: string, kind: ViewRow["kind"] = "Element"): NodeId {
  const row = look(session).rows.find((row) => row.text.startsWith(text) && isDeepStrictEqual(row.kind, kind));
  assert(row, `no row with ${text}`);
  return row.id;
}
const done = (answer: Refusal | null) => assert.equal(answer, null);
const names = new Set<string>();
function send(session: Session, intent: Intent) {
  names.add(typeof intent === "string" ? intent : Object.keys(intent)[0]);
  done(session.dispatch(intent));
}

// One UTF-16 unit and three bytes; two units and four bytes.
const WIDE = "一";
const ASTRAL = "😀";

Deno.test("every Intent, with wide characters", () => {
  const text = `<r><!--${WIDE}--><a k="1">${ASTRAL}</a><b/></r>`;
  const session = load(text);
  const step = (intent: Intent, expected: string) => {
    send(session, intent);
    look(session);
    assert.equal(saved(session), expected);
  };
  const a = rowId(session, "a");
  const b = rowId(session, "b");
  send(session, { SelectNode: a });
  assert.equal(look(session).selection?.id, a);
  send(session, { ExtendSelection: "Down" });
  assert.deepEqual(look(session).selection?.several, { count: 2, rows: { start: 2, end: 4 } });
  assert.equal(session.copy(b), `<a k="1">${ASTRAL}</a><b/>`);
  send(session, { SelectTo: a });
  assert.equal(look(session).selection?.several, null);
  assert.equal(session.copy(a), `<a k="1">${ASTRAL}</a>`);

  step({ SetAttribute: [a, WIDE, ASTRAL] }, text.replace(`k="1"`, `k="1" ${WIDE}="${ASTRAL}"`));
  step({ RenameAttribute: [a, WIDE, "n"] }, text.replace(`k="1"`, `k="1" n="${ASTRAL}"`));
  step({ RemoveAttribute: [a, "n"] }, text);
  step({ RenameTag: [a, WIDE] }, text.replace("<a", `<${WIDE}`).replace("</a", `</${WIDE}`));
  step("Undo", text);
  step("Redo", text.replace("<a", `<${WIDE}`).replace("</a", `</${WIDE}`));
  step("Undo", text);
  step({ EditComment: [rowId(session, WIDE, "Comment"), ASTRAL] }, text.replace(WIDE, ASTRAL));
  step("Undo", text);
  step({ Wrap: [b, WIDE] }, text.replace("<b/>", `<${WIDE}><b/></${WIDE}>`));
  step({ Unwrap: rowId(session, WIDE) }, text);
  step({ Remark: [b] }, text.replace("<b/>", "<!--<b/>-->"));
  // Beside `a` on one line it is its Trailing comment, which has no row.
  send(session, { SelectNode: a });
  const trailing = look(session).selection?.detail.trailing_comment;
  assert.equal(trailing?.content, "<b/>");
  step({ Unremark: trailing.id }, text);
  const b2 = rowId(session, "b");
  step({ Move: [b2, "Up"] }, `<r><!--${WIDE}--><b/><a k="1">${ASTRAL}</a></r>`);
  step({ Move: [b2, "Down"] }, text);
  step({ MoveTo: [b2, a, "Inside"] }, `<r><!--${WIDE}--><a k="1">${ASTRAL}<b/></a></r>`);
  step("Undo", text);
  const lines = `<r>\n  <!--${WIDE}-->\n  <a k="1">${ASTRAL}</a>\n  <b/>\n</r>`;
  step({ Format: rowId(session, "r") }, lines);
  step("Undo", text);
  step("FormatDocument", lines);
  step("Undo", text);
  step({ InsertNode: [a, "After", `<${WIDE}/>`] }, text.replace("<b/>", `<${WIDE}/><b/>`));
  const made = rowId(session, WIDE);
  assert.equal(session.cut(made), `<${WIDE}/>`);
  assert.equal(saved(session), text);
  step("Undo", text.replace("<b/>", `<${WIDE}/><b/>`));
  step({ DeleteNode: made }, text);

  send(session, "ToggleComments");
  assert.equal(look(session).comments_hidden, true);
  send(session, "ToggleComments");
  session.free();

  const other = load(`<?p ${WIDE}?><r>x<!--${WIDE}--><![CDATA[${WIDE}]]></r>`);
  const declaration = rowId(other, "<?p", { Declaration: "Generic" });
  send(other, { EditDeclaration: [declaration, `p ${ASTRAL}`] });
  send(other, { SelectNode: declaration });
  const root = rowId(other, "r");
  send(other, { ToggleCollapse: root });
  for (const intent of [{ CollapseLevel: root }, "CollapseAll", { ExpandLevel: root }, "ExpandAll"] as Intent[]) {
    send(other, intent);
  }
  const content = rowId(other, "x", { Text: { cdata: false } });
  send(other, { EditText: [content, ASTRAL + WIDE] });
  assert.equal(saved(other), `<?p ${ASTRAL}?><r>${ASTRAL}${WIDE}<!--${WIDE}--><![CDATA[${WIDE}]]></r>`);
  for (const row of look(other).rows) {
    send(other, { SelectNode: row.id });
    look(other);
  }
  const comment = load(`<!--${WIDE}--><r/>`);
  send(comment, { SelectNode: rowId(comment, WIDE, "Comment") });
  look(comment);
  assert.equal(look(other).unsaved, true);
  other.markSaved();
  assert.equal(look(other).unsaved, false);
});

Deno.test("two Elements with one ID are Problems", () => {
  const session = load(`<r><a id="${WIDE}"/><b id="${WIDE}"/></r>`);
  assert.deepEqual(look(session).problems, { total: 0, worst: null, current: null, check_due: true });
  send(session, "Lint");
  send(session, { SelectProblem: 1 });
  const snapshot = look(session);
  assert.deepEqual(snapshot.problems, { total: 2, worst: "Warning", current: 1, check_due: false });
  assert.deepEqual(snapshot.rows.map((row) => row.problem), [null, "Warning", "Warning"]);
  const entries = session.problems(0, 9);
  assert.deepEqual(entries.map(({ node, severity }) => [node, severity]), [
    [snapshot.rows[1].id, "Warning"],
    [snapshot.rows[2].id, "Warning"],
  ]);
  assert.equal(entries[1].message, `the ID '${WIDE}' is not unique (2 of 2)`);
  session.setLanguage("zh-TW");
  assert.equal(session.problems(1, 2)[0].message, `ID「${WIDE}」重複了（第 2 個，共 2 個）`);
  assert.deepEqual(session.problems(2, 9), []);
});

Deno.test("tags that differ in case have a fix", () => {
  const session = open(encode(`<!doctype html><DIV>${WIDE}</div>`), "a.html");
  send(session, "Lint");
  assert.equal(look(session).problems.worst, "Info");
  assert.equal(session.problems(0, 1)[0].has_fix, true);
  send(session, { FixProblem: 0 });
  assert.equal(saved(session), `<!doctype html><div>${WIDE}</div>`);
});

Deno.test("a closed row of Markdown has its text", () => {
  const session = open(encode(`# ${WIDE} *${ASTRAL}*\n\n### b\n`), "a.md");
  assert.equal(session.hasRoot(), false);
  assert.deepEqual(look(session).rows.map((row) => row.preview), [`${WIDE} ${ASTRAL}`, "b"]);
  send(session, "Lint");
  send(session, { FixProblem: 0 });
  assert.equal(saved(session), `# ${WIDE} *${ASTRAL}*\n\n## b\n`);
});

Deno.test("the files of a DTD are asked for", () => {
  const session = load(`<!DOCTYPE r SYSTEM "${WIDE}.dtd"><r/>`);
  send(session, "Lint");
  assert.equal(look(session).resource_request, `${WIDE}.dtd`);
  const text = encode('<!ENTITY % b SYSTEM "b.dtd"> %b;');
  send(session, { ResourceLoaded: [`${WIDE}.dtd`, { Ok: [...text] }] });
  assert.equal(look(session).resource_request, "b.dtd");
  send(session, { ResourceLoaded: ["b.dtd", { Err: "NoFiles" }] });
  assert.equal(look(session).resource_request, null);
});

Deno.test("a match is where JavaScript finds it", () => {
  const session = load(`<r><a k="${ASTRAL}${WIDE}key${WIDE}key"/></r>`);
  send(session, { Search: "key" });
  send(session, "ToggleFilter");
  send(session, "NextMatch");
  send(session, "PreviousMatch");
  const snapshot = look(session);
  assert.deepEqual([snapshot.search?.total, snapshot.search?.current], [1, 0]);
  const row = snapshot.rows.find((row) => row.matches.length > 0);
  assert(row);
  assert.deepEqual(row.matches.map(({ start, end }) => row.text.slice(start, end)), ["key", "key"]);
});

Deno.test("a color is where JavaScript finds it", () => {
  const { rows } = look(load(`<${WIDE} k="${ASTRAL}${WIDE}" b="x"/>`));
  const colored = rows[0].colors.map(({ start, end, kind }) => [kind, rows[0].text.slice(start, end)]);
  assert.deepEqual(colored, [
    ["Tag", WIDE],
    ...[["Name", "k"], ["Mark", "="], ["Value", `"${ASTRAL}${WIDE}"`]],
    ...[["Name", "b"], ["Mark", "="], ["Value", '"x"']],
  ]);

  const session = load(`<r>\n${ASTRAL}<b>${WIDE}</b></r>`);
  send(session, "ShowRaw");
  const { text, colors } = look(session).raw!.lines[1];
  assert.deepEqual(colors.map(({ start, end }) => text.slice(start, end)), [
    "<",
    "b",
    ">",
    "</",
    "b",
    "></",
    "r",
    ">",
  ]);
});

Deno.test("typing in the Raw pane goes where JavaScript means", () => {
  const session = load(`<r>\r\n  ${WIDE}${ASTRAL}x\r\n</r>`);
  send(session, "ShowRaw");
  send(session, "ToggleWhitespace");
  // After the two spaces, the wide character and the emoji: 2 + 1 + 2.
  done(session.editBuffer(1, 5, 1, 6, `${ASTRAL}y`));
  assert.equal(session.rawText(), `<r>\r\n  ${WIDE}${ASTRAL}${ASTRAL}y\r\n</r>`);
  assert.deepEqual(look(session).raw?.caret, { line: 1, column: 8 });
  assert.equal(look(session).raw?.lines[1].text, `  ${WIDE}${ASTRAL}${ASTRAL}y`);
  done(session.moveCaret(1, 3));
  assert.deepEqual(look(session).raw?.caret, { line: 1, column: 3 });

  const refused = { message: "no such place in the text" };
  assert.deepEqual(session.moveCaret(1, 4), refused, "inside the emoji");
  assert.deepEqual(session.moveCaret(1, 9), refused, "past the end of the line");
  assert.deepEqual(session.editBuffer(3, 0, 3, 0, "x"), refused, "past the last line");
  assert.deepEqual(session.editBuffer(1, 3, 1, 1, "x"), refused, "backwards");

  // From the end of a line to the start of the next: the whole line break.
  done(session.editBuffer(0, 3, 1, 0, ""));
  send(session, "Apply");
  send(session, "ShowTree");
  assert.equal(saved(session), `<r>  ${WIDE}${ASTRAL}${ASTRAL}y\r\n</r>`);
  assert.equal(session.rawText(), undefined);
  assert.equal(session.usesCrlf(), true);
});

Deno.test("random typing leaves the same text as in JavaScript", () => {
  let seed = 7;
  const random = (below: number) => (seed = (seed * 48271) % 2147483647) % below;
  const session = load(`<r>\n${WIDE}\n${ASTRAL}</r>`);
  send(session, "ShowRaw");
  let expected = session.rawText()!;
  const place = () => {
    const lines = expected.split("\n");
    const line = random(lines.length);
    const starts = [0];
    for (const character of lines[line]) starts.push(starts.at(-1)! + character.length);
    const column = starts[random(starts.length)];
    return { line, column, at: lines.slice(0, line).join("\n").length + (line && 1) + column };
  };
  for (let step = 0; step < 2000; step++) {
    const [from, to] = [place(), place()].sort((a, b) => a.at - b.at);
    const end = random(3) ? from : to;
    const text = ["", "a", WIDE, ASTRAL, `${ASTRAL}\n${WIDE}`][random(5)];
    done(session.editBuffer(from.line, from.column, end.line, end.column, text));
    expected = expected.slice(0, from.at) + text + expected.slice(end.at);
    assert.equal(session.rawText(), expected);
    // Typing the same as is there only moves the caret.
    const caret = session.snapshot(0, 0).raw!.caret;
    const before = expected.slice(0, from.at + text.length).split("\n");
    assert.deepEqual(caret, { line: before.length - 1, column: before.at(-1)!.length });
  }
});

Deno.test("a Repair marks what JavaScript shows", () => {
  const broken = `<r>${WIDE}${ASTRAL}<a>x</r>`;
  const session = load(broken);
  const pane = look(session).repair;
  assert(pane?.loading);
  const marked = pane.rows.flatMap((row) =>
    "New" in row ? row.New.changed.map(({ start, end }) => row.New.text.slice(start, end)) : []
  );
  assert.deepEqual(marked, ["</a>"]);
  send(session, "DeclineRepair");
  assert.equal(look(session).raw?.has_tree, false);
  assert(look(session).raw?.lines[0].error);
  done(session.editBuffer(0, 0, 0, 0, "x"));
  send(session, "Cancel");
  assert.equal(saved(session), broken);

  const accepted = load(broken);
  send(accepted, "AcceptRepair");
  look(accepted);
  assert.equal(saved(accepted), `<r>${WIDE}${ASTRAL}<a>x</a></r>`);

  // What goes is marked as well.
  const gone = look(load(`<r>${WIDE}${ASTRAL} & x</r>`)).repair?.rows.flatMap((row) =>
    "Old" in row ? row.Old.changed.map(({ start, end }) => row.Old.text.slice(start, end)) : []
  );
  assert.deepEqual(gone, ["&"]);
});

Deno.test("saved bytes are the file's", () => {
  for (const text of [`\uFEFF<r>\r\n${ASTRAL}\n</r>\r\n  `, `<r>${WIDE}`, "<r/>"]) {
    assert.deepEqual(load(text).bytes(), encode(text));
  }
});

Deno.test("what is refused is returned, what fails is thrown", () => {
  const session = load(`<r k="1"/>`);
  const id = rowId(session, "r");
  assert(session.dispatch({ DeleteNode: id })?.message);
  assert(session.checkNewAttribute(id, "k")?.message);
  assert.equal(session.checkNewAttribute(id, WIDE), null);
  assert.notEqual(typeof session.copy(9999), "string");
  assert(typeof session.cut(id) === "object");
  assert.throws(() => open(new Uint8Array([0x3c, 0xe9]), "a.xml"), (error) => error === "NotUtf8");
  assert.throws(() => open(encode("{}"), "a.json"), (error) => error === "UnrecognizedExtension");
});

Deno.test("a reason is told in the language chosen last", () => {
  const session = open(encode("<r><a></r>"), "a.xml", "zh-TW");
  const error = () => session.snapshot(0, 1).repair!.rows[0];
  assert.deepEqual(error(), { Error: { line: 1, column: 4, message: "<a> 沒有結束標籤" } });
  session.setLanguage("en");
  assert.deepEqual(error(), { Error: { line: 1, column: 4, message: "<a> has no end tag" } });
  session.setLanguage("zh-TW");
  assert.match(session.dispatch("Undo")!.message, /建議的修改/);
  send(session, "DeclineRepair");
  assert.equal(session.snapshot(0, 1).raw!.lines[0].error, "<a> 沒有結束標籤");
  assert.match(session.moveCaret(9, 9)!.message, /文字/);
});

Deno.test("dropAt says where dragged Nodes go, or why not", () => {
  const session = load("<r>\n  <a/>\n  <b/>\n</r>");
  const [r, a, b] = ["r", "a", "b"].map((tag) => rowId(session, tag));
  const place = { target: b, position: "After", line_row: 3, line_depth: 1 } as const;
  assert.deepEqual(session.dropAt(a, 2, "Bottom", 0), place);
  assert.deepEqual(session.dragged(a), { start: 1, end: 2 });
  assert.equal(session.dropAt(a, 1, "Top", 1), null);
  assert.match((session.dropAt(a, 0, "Top", 0) as Refusal).message, /root/);
  send(session, { MoveTo: [a, place.target, place.position] });
  assert.equal(saved(session), "<r>\n  <b/>\n  <a/>\n</r>");
  assert.equal(session.dropAt(a, 9, "Top", 0), null);
  assert.deepEqual(session.dropAt(b, 9, "Top", 0), { target: r, position: "Inside", line_row: 0, line_depth: 0 });
});

Deno.test("types.ts has every Intent, and each was sent", () => {
  let message = "";
  try {
    load("<r/>").dispatch("None" as Intent);
  } catch (error) {
    message = String(error);
  }
  const known = [...message.matchAll(/`(\w+)`/g)].map((match) => match[1]).slice(1);
  assert(known.length > 30, message);
  assert.deepEqual([...names, "EditBuffer", "MoveCaret"].sort(), known.sort());
});

Deno.test("types.ts has every field of a Snapshot and a Problem, and no other", async () => {
  // The real answers, as literals: TypeScript refuses a field it does not know.
  const samples = [...seen.values()].map((snapshot) => JSON.stringify(snapshot));
  const twice = load('<r><a id="x"/><b id="x"/></r>');
  send(twice, "Lint");
  const problems = JSON.stringify(twice.problems(0, 2));
  const source = await Deno.readTextFile(new URL("../src/types.ts", import.meta.url));
  const received = source.indexOf("export interface Range ");
  const directory = await Deno.makeTempDir();
  const write = async (name: string, types: string) => {
    await Deno.writeTextFile(`${directory}/${name}_types.ts`, types);
    const text = `import type { Problem, Snapshot } from "./${name}_types.ts";\n` +
      `export const problems: Problem[] = ${problems};\n` +
      `export const samples: Snapshot[] = [\n${samples.join(",\n")}\n];\n`;
    await Deno.writeTextFile(`${directory}/${name}.ts`, text);
  };
  const check = async (names: string[]) => {
    const config = new URL("../deno.json", import.meta.url).pathname;
    const files = names.map((name) => `${directory}/${name}.ts`);
    const output = await new Deno.Command(Deno.execPath(), {
      args: ["check", "--config", config, ...files],
      env: { NO_COLOR: "1" },
    }).output();
    return { passed: output.success, errors: new TextDecoder().decode(output.stderr) };
  };
  try {
    await write("whole", source);
    const whole = await check(["whole"]);
    assert(whole.passed, whole.errors);

    // And the check itself works: without any one field there is an error.
    const fields = [...source.slice(received).matchAll(/(?<=[{;]\s*)(\w+)(?=: )/g)]
      .filter((field) => /^[a-z]/.test(field[1]));
    const without = fields.map((field, index) => `without_${field[1]}_${index}`);
    for (const [index, field] of fields.entries()) {
      const at = received + field.index;
      await write(without[index], source.slice(0, at) + `not_${field[1]}?` + source.slice(at + field[1].length));
    }
    const { errors } = await check(without);
    assert(fields.length > 40);
    assert.deepEqual(without.filter((name) => !errors.includes(`/${name}.ts:`)), []);
  } finally {
    await Deno.remove(directory, { recursive: true });
  }
});
