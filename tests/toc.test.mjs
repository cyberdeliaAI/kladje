import test from "node:test";
import assert from "node:assert/strict";
import { EditorState } from "@codemirror/state";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { tocBlock, tocRange, tocUpdate } from "../editor-src/toc.mjs";

const state = doc => EditorState.create({doc, extensions: [markdown({base: markdownLanguage})]});
const apply = (doc, list) => {
  const before = state(doc);
  const update = tocUpdate(before, list);
  return update?.spec ? before.update(update.spec).state.doc.toString() : update;
};

test("an existing table of contents is found between its markers, never in code", () => {
  const doc = "# Notes\n\n```\n<!-- toc -->\n```\n\n<!-- toc -->\n\n- [Old](#old)\n\n<!-- tocstop -->\n\n## New\n";
  const range = tocRange(state(doc));
  assert.equal(doc.slice(range.from, range.to), "<!-- toc -->\n\n- [Old](#old)\n\n<!-- tocstop -->");
  assert.equal(tocRange(state("```\n<!-- toc -->\n<!-- tocstop -->\n```\n")), null);
  assert.equal(tocRange(state("<!-- toc -->\n\nNo end marker\n")), null);
  assert.equal(tocRange(state("> <!-- toc -->\n>\n> <!-- tocstop -->\n")), null);
});

test("updating replaces only the list and reports a list that is already current", () => {
  const doc = "Intro\n\n<!-- toc -->\n\n- [Old](#old)\n\n<!-- tocstop -->\n\nAfter\n";
  assert.equal(apply(doc, "- [New](#new)"), "Intro\n\n<!-- toc -->\n\n- [New](#new)\n\n<!-- tocstop -->\n\nAfter\n");
  assert.deepEqual(apply(doc, "- [Old](#old)"), {current: true});
  assert.equal(apply("No markers here\n", "- [A](#a)"), null);
  assert.equal(tocBlock("- [A](#a)"), "<!-- toc -->\n\n- [A](#a)\n\n<!-- tocstop -->");
});
