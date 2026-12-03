import assert from "node:assert/strict";
import test from "node:test";
import {EditorSelection, EditorState, Text} from "@codemirror/state";
import {documentLanguage} from "../editor-src/markdown-language.mjs";
import {activeInlineFormats} from "../editor-src/inline-format-state.mjs";

function active(markdown, ...ranges) {
  const doc = Text.of(markdown.split("\n"));
  const state = EditorState.create({
    doc,
    extensions: [documentLanguage(doc), EditorState.allowMultipleSelections.of(true)],
    selection: EditorSelection.create(ranges.map(([from, to = from]) => EditorSelection.range(from, to))),
  });
  return [...activeInlineFormats(state)];
}

test("formatting at the caret follows parsed Markdown and handles nested styles", () => {
  assert.deepEqual(active("***word***", [3]), ["bold", "italic"]);
  assert.deepEqual(active("**word**", [6]), ["bold"]);
  assert.deepEqual(active("**word**", [0]), []);
  assert.deepEqual(active("**word**", [8]), []);
  assert.deepEqual(active("\\*plain*", [4]), []);
  assert.deepEqual(active("**missing", [3]), []);
  assert.deepEqual(active("`**literal**`", [5]), ["code"]);
  assert.deepEqual(active("~~removed~~", [4]), ["strike"]);
  assert.deepEqual(active("```\n**literal**\n```", [8]), []);
});

test("formatting is active when it covers all selected text and ranges", () => {
  assert.deepEqual(active("**bold** and _italic_", [5, 2]), ["bold"]);
  assert.deepEqual(active("**bold** and _italic_", [2, 12]), []);
  assert.deepEqual(active("**one**__two__", [2, 12]), ["bold"]);
  assert.deepEqual(active("**one** **two**", [2, 13]), []);
  assert.deepEqual(active("**one** **two**", [3], [11]), ["bold"]);
  assert.deepEqual(active("**one** two", [3], [10]), []);
  assert.deepEqual(active("**both and _nested_**", [2, 19]), ["bold"]);
});
