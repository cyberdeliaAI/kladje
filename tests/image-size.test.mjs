import test from "node:test";
import assert from "node:assert/strict";
import { EditorState } from "@codemirror/state";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { imageAt, imageMenuActions, resizeImage } from "../editor-src/image-size.mjs";

const state = (text, needle) => EditorState.create({
  doc: text, selection: {anchor: text.indexOf(needle)}, extensions: [markdown({base: markdownLanguage})],
});
const resize = (text, needle, command) => {
  const before = state(text, needle);
  const spec = resizeImage(before, command);
  return spec && before.update(spec).state.doc.toString();
};

test("a Markdown image becomes an HTML image with a width and back", () => {
  const text = "Before ![The harbour at low tide](harbour.jpg) after";
  const half = resize(text, "harbour", "image_size_50");
  assert.equal(half, "Before <img src=\"harbour.jpg\" alt=\"The harbour at low tide\" width=\"50%\"> after");
  assert.equal(resize(half, "harbour", "image_size_75"),
    "Before <img src=\"harbour.jpg\" alt=\"The harbour at low tide\" width=\"75%\"> after");
  assert.equal(resize(half, "harbour", "image_size_original"), text);
});

test("titles, spaces, escapes and quotes survive the round trip", () => {
  const text = "![A \\[map\\] & \"key\"](<my route (old).png> \"Route\")";
  const wide = resize(text, "map", "image_size_100");
  assert.equal(wide, "<img src=\"my%20route%20(old).png\" alt=\"A [map] &amp; &quot;key&quot;\" title=\"Route\" width=\"100%\">");
  assert.equal(resize(wide, "img", "image_size_original"), "![A \\[map\\] & \"key\"](my%20route%20(old).png \"Route\")");
  assert.equal(resize("![x](a\\(1\\).png)", "x", "image_size_25"), "<img src=\"a(1).png\" alt=\"x\" width=\"25%\">");
  assert.equal(resize("<img src='b c.png' alt=x width=40>", "img", "image_size_original"), "![x](<b c.png>)");
});

test("character references keep their meaning in both directions", () => {
  const text = "![Caf&eacute; &amp; bar](map.png?a=1&amp;b=2 \"&quot;Old&quot; harbour\")";
  const half = resize(text, "Caf", "image_size_50");
  assert.equal(half, "<img src=\"map.png?a=1&amp;b=2\" alt=\"Caf&eacute; &amp; bar\" title=\"&quot;Old&quot; harbour\" width=\"50%\">");
  assert.equal(resize(half, "img", "image_size_original"), "![Caf&eacute; & bar](map.png?a=1&b=2 \"\\\"Old\\\" harbour\")");
  // A backslash before & in Markdown means a literal ampersand, so HTML gets &amp;amp;.
  assert.equal(resize("![Fish \\&amp; chips](f.png)", "Fish", "image_size_25"),
    "<img src=\"f.png\" alt=\"Fish &amp;amp; chips\" width=\"25%\">");
  // Resizing HTML keeps its values as written, also quotes inside single quotes.
  assert.equal(resize("<img src=\"x.png\" alt='Caf&eacute; \"Noir\"' width=\"50%\">", "x.png", "image_size_25"),
    "<img src=\"x.png\" alt=\"Caf&eacute; &quot;Noir&quot;\" width=\"25%\">");
  // An &amp; that would form another reference stays written as &amp;.
  assert.equal(resize("<img src=\"a.png\" alt=\"&amp;copy;\" width=\"50%\">", "a.png", "image_size_original"), "![&amp;copy;](a.png)");
});

test("HTML images keep other attributes, drop a fixed height and stay HTML", () => {
  const text = "<img class=\"wide\" src=\"photo.png\" height=\"300\" width=\"240\" />";
  assert.equal(resize(text, "photo", "image_size_50"), "<img class=\"wide\" src=\"photo.png\" width=\"50%\" />");
  assert.equal(resize(text, "photo", "image_size_original"), "<img class=\"wide\" src=\"photo.png\" height=\"300\" />");
  const block = "Intro\n\n<img src=\"one.png\"> <img src=\"two.png\">\n";
  assert.equal(resize(block, "two", "image_size_25"), "Intro\n\n<img src=\"one.png\"> <img src=\"two.png\" width=\"25%\">\n");
});

test("only images in text are found, and only sizes that change something are offered", () => {
  assert.equal(imageAt(state("`![no](code.png)`", "no")), null);
  assert.equal(imageAt(state("![ref][r]\n\n[r]: z.png", "ref")), null);
  assert.equal(imageAt(state("[a link](page.md)", "link")), null);
  assert.equal(imageAt(state("<b>bold</b>", "bold")), null);
  const image = imageAt(state("<img src=\"a.png\" width=\"50%\">", "a.png"));
  assert.deepEqual(imageMenuActions(image), ["image_size_25", "image_size_75", "image_size_100", "image_size_original"]);
  assert.deepEqual(imageMenuActions(imageAt(state("![a](a.png)", "a"))).at(-1), "image_size_100");
  assert.equal(resize("![a](a.png)", "a", "image_size_original"), null);
  assert.equal(resize("![a](a.png)", "a", "bold"), null);
});
