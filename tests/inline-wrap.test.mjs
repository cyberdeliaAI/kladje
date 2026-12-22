import test from "node:test";
import assert from "node:assert/strict";
import { EditorState, EditorSelection } from "@codemirror/state";
import { documentLanguage } from "../editor-src/markdown-language.mjs";
import { adjustable } from "../editor-src/adjustable.mjs";
import { inlineWrapChange, linkChange } from "../editor-src/inline-wrap.mjs";

// «…» marks the selection before and after the command.
function edit(source, change) {
  const from = source.indexOf("«"), to = source.indexOf("»") - 1;
  const text = source.replace(/[«»]/g, "");
  const state = EditorState.create({doc: text, selection: EditorSelection.single(from, to), extensions: [documentLanguage(EditorState.create({doc: text}).doc)]});
  const next = state.update(state.changeByRange(range => change(state, range))).state;
  const {main} = next.selection, result = next.doc.toString();
  return result.slice(0, main.from) + "«" + result.slice(main.from, main.to) + "»" + result.slice(main.to);
}
const wrap = marker => (state, range) => inlineWrapChange(state, range, marker);

test("emphasis leaves selected spaces and line breaks outside its markers", () => {
  assert.equal(edit("make «word »loud", wrap("**")), "make **«word»** loud");
  assert.equal(edit("make« word» loud", wrap("*")), "make *«word»* loud");
  assert.equal(edit("«A whole line\n»next", wrap("~~")), "~~«A whole line»~~\nnext");
  assert.equal(edit("«A whole line\n»next", wrap("`")), "`«A whole line»`\nnext");
  assert.equal(edit("a« »b", wrap("**")), "a**« »**b", "only whitespace is wrapped as it is");
});

test("the same command takes its markers away again, also with a space selected", () => {
  for (const marker of ["**", "*", "~~", "==", "$"]) {
    const once = edit("say «word » now", wrap(marker));
    assert.equal(once, `say ${marker}«word»${marker}  now`);
    assert.equal(edit(once, wrap(marker)), "say «word»  now");
  }
  assert.equal(edit("«**word** »x", wrap("**")), "«word» x");
  assert.equal(edit("***«word»***", wrap("*")), "**«word»**");
  assert.equal(edit("***«word»***", wrap("**")), "*«word»*");
  assert.equal(edit("**«»**", wrap("**")), "«»");
});

test("a link label stays one label and an address becomes the destination", () => {
  assert.equal(edit("see «a]b» here", linkChange), "see [a\\]b](«url») here");
  assert.equal(edit("see «[1]» here", linkChange), "see [[1]](«url») here");
  assert.equal(edit("see «a\\]b» here", linkChange), "see [a\\]b](«url») here");
  assert.equal(edit("«![logo](a.png)»", linkChange), "[![logo](a.png)](«url»)");
  assert.equal(edit("«A title\n»next", linkChange), "[A title](«url»)\nnext");
  assert.equal(edit("at «https://example.com/a»", linkChange), "at [«»](https://example.com/a)");
  assert.equal(edit("at «www.example.com»", linkChange), "at [«»](https://www.example.com)");
  assert.equal(edit("at «»", linkChange), "at [«text»](url)");
});

test("an adjusted editor setting also applies to the next document", () => {
  const size = adjustable(EditorState.tabSize.of(4));
  const open = () => EditorState.create({extensions: [size.extension()]});
  const first = open();
  assert.equal(first.tabSize, 4);
  assert.equal(first.update({effects: size.set(EditorState.tabSize.of(8))}).state.tabSize, 8);
  assert.equal(open().tabSize, 8);
});
