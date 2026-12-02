import test from "node:test";
import assert from "node:assert/strict";
import {EditorState} from "@codemirror/state";
import {markdown} from "@codemirror/lang-markdown";
import {expandBlockTemplate} from "../editor-src/block-templates.mjs";

function expand(doc, head = doc.length) {
  const state = EditorState.create({doc, selection: {anchor:head}, extensions: [markdown()]});
  const change = expandBlockTemplate(state);
  return change && state.update(change).state;
}
test("Tab expands only a whole top-level template and selects its editable label", () => {
  for (const [command,label] of [["/table","Column 1"],["/mermaid","Start"]]) {
    const doc = "Before\n" + command + "\nAfter";
    const next = expand(doc, 7 + command.length);
    assert.ok(next.doc.toString().startsWith("Before\n\n"));
    assert.ok(next.doc.toString().endsWith("\n\nAfter"));
    assert.equal(next.sliceDoc(next.selection.main.from, next.selection.main.to), label);
  }
  for (const doc of ["```md\n/table", "> /table", "text /mermaid", "    /table", "/tables"])
    assert.equal(expand(doc), null);
});
