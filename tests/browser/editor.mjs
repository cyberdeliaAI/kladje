// The shipped page with the real editor bundle, in a real browser engine.
// Run with `npm run test:browser` on macOS. `npm test` leaves this file out,
// because it needs Swift and a compiled development server.
import test, { after, before, beforeEach } from "node:test";
import assert from "node:assert/strict";
import { settles, startPage } from "./page.mjs";

let page;
before(async () => { page = await startPage(); });
beforeEach(() => page.reset());
after(() => page?.stop());

const activeParagraph = () => page.evaluate(() =>
  Array.from(document.querySelectorAll("#editor-pane .writing-paragraph"), line => line.textContent));
const layout = () => page.evaluate(() => {
  const scroller = document.querySelector("#editor-pane .cm-scroller");
  return {
    // The first gutter element only reserves the width of the largest number.
    numbers: Array.from(document.querySelectorAll("#editor-pane .cm-lineNumbers .cm-gutterElement"), line => line.textContent).slice(1),
    wraps: scroller.scrollWidth <= scroller.clientWidth,
  };
});

test("a document opens with its source, preview and name, ready for typing", async () => {
  const name = await page.open("# Harbour\n\nBoats *and* rain.");
  await settles(() => page.evaluate(() => Array.from(document.querySelectorAll("#preview h1, #preview p, #preview em"),
    element => [element.localName, element.textContent])), [["h1", "Harbour"], ["p", "Boats and rain."], ["em", "and"]]);
  assert.equal(await page.evaluate(() => document.querySelector("#doc-name span").textContent), name);
  assert.ok(await page.evaluate(() => document.activeElement.matches("#editor-pane .cm-content")), "the source has the focus");
});

test("typed text appears in the source and the preview", async () => {
  await page.open("rain");
  await page.type("Boats and ");
  await settles(() => page.source(), "Boats and rain");
  await settles(() => page.evaluate(() => document.getElementById("preview").textContent.trim()), "Boats and rain");
});

test("Focus Mode marks exactly one paragraph, also after another document loads", async () => {
  await page.open("one\n\ntwo");
  await page.menu("focus_mode");
  await settles(activeParagraph, ["one"]);
  await page.open("first line\nsame paragraph\n\nlast");
  await settles(activeParagraph, ["first line", "same paragraph"], "the new document has its own active paragraph");
  await page.press("ArrowDown", { times: 3 });
  await settles(activeParagraph, ["last"], "the mark follows the cursor");
});

test("line numbers and unwrapped lines survive loading another document", async () => {
  const long = "word ".repeat(200).trim();
  await page.open(long);
  await settles(layout, { numbers: [], wraps: true }, "the defaults");
  await page.menu("gutter");
  await page.menu("wrap");
  await settles(layout, { numbers: ["1"], wraps: false });
  await page.open(long + "\n\nend");
  await settles(layout, { numbers: ["1", "2", "3"], wraps: false }, "the new document");
});

test("a file opened from a blank draft loads in the same window and keeps the editor's options", async () => {
  await page.blank();
  const name = await page.write("one\n\ntwo");
  for (const command of ["focus_mode", "gutter"]) await page.menu(command);
  await page.evaluate(name => {
    window.sameWindow = true;
    window.__dev.answers.open = name;
    window.__dev.menu("open");
  }, name);
  await settles(() => page.source(), "one\n\ntwo");
  assert.ok(await page.evaluate(() => window.sameWindow === true), "the page was not replaced");
  await settles(activeParagraph, ["one"]);
  await settles(layout, { numbers: ["1", "2", "3"], wraps: true });
  await page.type("At ");
  await settles(() => page.source(), "At one\n\ntwo", "the source accepts typing again");
});

test("bold leaves a trailing space outside, and the same command takes it away", async () => {
  await page.open("make word loud");
  await page.select("word ");
  await page.menu("bold");
  await settles(() => page.source(), "make **word** loud");
  await settles(() => page.selectedText(), "word");
  await settles(() => page.evaluate(() => document.querySelector("#preview strong")?.textContent), "word");
  await page.menu("bold");
  await settles(() => page.source(), "make word loud");
});

test("bold on a whole line leaves its line break outside", async () => {
  await page.open("A whole line\nnext");
  await page.press("ArrowDown", { shift: true });
  await settles(async () => (await page.selectedText()).trimEnd(), "A whole line");
  await page.menu("bold");
  await settles(() => page.source(), "**A whole line**\nnext");
});

test("a link on a word with a trailing space selects the address to type", async () => {
  await page.open("see word here");
  await page.select("word ");
  await page.menu("link");
  await settles(() => page.source(), "see [word](url) here");
  await settles(() => page.selectedText(), "url");
  await page.type("a.md");
  await settles(() => page.source(), "see [word](a.md) here");
});

test("a link on an address with a trailing space makes it the destination", async () => {
  await page.open("see www.example.com here");
  await page.select("www.example.com ");
  await page.menu("link");
  await settles(() => page.source(), "see [](https://www.example.com) here");
  await page.type("site");
  await settles(() => page.source(), "see [site](https://www.example.com) here", "the cursor is in the label");
});

test("a numbered list counts on across blank lines and can be taken away again", async () => {
  const text = "one\n\ntwo\n\n\nthree";
  await page.open(text);
  await page.select(text);
  await page.menu("numbered");
  await settles(() => page.source(), "1. one\n\n2. two\n\n\n3. three");
  await page.menu("numbered");
  await settles(() => page.source(), text);
});

test("a right-click on the status bar opens no menu, so none can offer Reload", async () => {
  await page.open("Some text");
  assert.deepEqual(await page.rightClick("#statusbar"), { trusted: true, prevented: true, menu: null });
});

test("a right-click in the source opens the native editing menu", async () => {
  await page.open("Some text");
  const { trusted, prevented, menu } = await page.rightClick("#editor-pane .cm-line");
  assert.deepEqual({ trusted, prevented }, { trusted: true, prevented: false });
  assert.ok(menu?.includes("WKMenuItemIdentifierPaste"), "the menu can paste: " + menu);
  assert.ok(!menu.includes("WKMenuItemIdentifierReload"), "the menu cannot reload: " + menu);
});

test("undo takes back a format command but not the typing before it", async () => {
  await page.open("rain");
  await page.type("heavy ");
  await settles(() => page.source(), "heavy rain");
  await page.press("ArrowRight", { times: 4, shift: true });
  await settles(() => page.selectedText(), "rain");
  await page.menu("bold");
  await settles(() => page.source(), "heavy **rain**");
  await page.menu("undo");
  await settles(() => page.source(), "heavy rain");
  await settles(() => page.selectedText(), "rain", "the selection returns too");
  await page.menu("redo");
  await settles(() => page.source(), "heavy **rain**");
});
