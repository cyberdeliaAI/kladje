import { ensureSyntaxTree } from "@codemirror/language";

export const tableTemplate = "| Column 1 | Column 2 |\n| --- | --- |\n| Cell | Cell |";
export const mermaidTemplate = "```mermaid\nflowchart LR\n    A[Start] --> B[Finish]\n```";

export function expandBlockTemplate(state) {
  const selection = state.selection.main;
  if (state.readOnly || !selection.empty || state.selection.ranges.length !== 1) return null;
  const line = state.doc.lineAt(selection.head);
  if (line.to !== selection.head || !["/table", "/mermaid"].includes(line.text)) return null;
  const tree = ensureSyntaxTree(state, line.to, 80);
  const paragraph = tree?.resolveInner(line.from, 1);
  if (paragraph?.name !== "Paragraph" || paragraph.parent?.name !== "Document") return null;
  const table = line.text === "/table";
  const template = table ? tableTemplate : mermaidTemplate;
  const before = line.number > 1 && state.doc.line(line.number - 1).text.trim() ? "\n" : "";
  const after = line.number < state.doc.lines && state.doc.line(line.number + 1).text.trim() ? "\n" : "";
  const label = table ? "Column 1" : "Start";
  const anchor = line.from + before.length + template.indexOf(label);
  return {changes: {from: line.from, to: line.to, insert: before + template + after},
    selection: {anchor, head: anchor + label.length}, userEvent: "input", scrollIntoView: true};
}
