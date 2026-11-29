// Table of contents. The list sits between two HTML comments, the markers
// other Markdown tools use too, so the same command can update it later.
import { ensureSyntaxTree } from "@codemirror/language";

export const TOC_START = "<!-- toc -->";
export const TOC_END = "<!-- tocstop -->";

export const tocBlock = list => `${TOC_START}\n\n${list}\n\n${TOC_END}`;

/**
 * The range from the start marker to the end marker of the first table of
 * contents, or null. Only markers at the top level count, never in code.
 */
export function tocRange(state) {
  const tree = ensureSyntaxTree(state, state.doc.length, 200);
  if (!tree) return null;
  let from = null;
  for (let node = tree.topNode.firstChild; node; node = node.nextSibling) {
    if (node.name !== "CommentBlock") continue;
    const text = state.sliceDoc(node.from, node.to).trim();
    if (from === null && text === TOC_START) from = node.from;
    else if (from !== null && text === TOC_END) return {from, to: node.to};
  }
  return null;
}

/**
 * The change that writes `list` into the existing table of contents, or null
 * when there is none. `current` means it already says exactly this.
 */
export function tocUpdate(state, list) {
  const range = tocRange(state);
  if (!range) return null;
  const insert = tocBlock(list);
  if (state.sliceDoc(range.from, range.to) === insert) return {current: true};
  return {current: false, spec: {changes: {...range, insert}, scrollIntoView: true, userEvent: "input"}};
}
