import { syntaxTree } from "@codemirror/language";

const formats = new Map([
  ["StrongEmphasis", "bold"],
  ["Emphasis", "italic"],
  ["Strikethrough", "strike"],
  ["InlineCode", "code"],
]);

function coveringNode(tree, name, from, inside = false) {
  for (let node = tree.resolveInner(from, 1); node; node = node.parent) {
    if (node.name === name && node.to > from && (!inside || node.from < from)) return node;
  }
  return null;
}

function coversRange(tree, name, {from, to, empty}) {
  let node = coveringNode(tree, name, from, empty);
  while (node && node.to < to) node = coveringNode(tree, name, node.to);
  return node !== null;
}

export function activeInlineFormats(state) {
  const tree = syntaxTree(state);
  const {ranges} = state.selection;
  const active = new Set();
  for (const [node, format] of formats) {
    if (ranges.every(range => coversRange(tree, node, range))) active.add(format);
  }
  return active;
}
