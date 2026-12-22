import { EditorSelection } from "@codemirror/state";
import { inlineCodeChange } from "./inline-code.mjs";

const lineBreaks = [text => text.replace(/^\n+/, ""), text => text.replace(/\n+$/, "")];
const whitespace = [text => text.trimStart(), text => text.trimEnd()];

/**
 * `range` without the line breaks or whitespace at its ends. Emphasis next to a
 * space is not emphasis in Markdown, and a triple click selects the line break.
 */
function inside(state, range, [trimStart, trimEnd]) {
  const text = state.sliceDoc(range.from, range.to);
  if (!trimStart(text)) return range;
  const from = range.from + text.length - trimStart(text).length;
  const to = range.to - text.length + trimEnd(text).length;
  return range.anchor <= range.head ? EditorSelection.range(from, to) : EditorSelection.range(to, from);
}

/** Toggle an inline marker such as ** or ` around one selection range. */
export function inlineWrapChange(state, selected, marker) {
  if (marker === "`") return inlineCodeChange(state, inside(state, selected, lineBreaks));
  const len = marker.length, ch = marker[0];
  // `*` and `**` share a character: one star is italic, two bold, three both.
  const present = run => (ch === "*" ? (len === 1 ? run % 2 === 1 : run >= 2) : run >= len);
  const runBefore = pos => {
    let n = 0;
    while (n < 3 && pos - n > 0 && state.sliceDoc(pos - n - 1, pos - n) === ch) n++;
    return n;
  };
  const runAfter = pos => {
    let n = 0;
    while (n < 3 && state.sliceDoc(pos + n, pos + n + 1) === ch) n++;
    return n;
  };
  const range = inside(state, selected, whitespace);
  for (const { from, to } of [selected, range]) {
    if (present(Math.min(runBefore(from), runAfter(to)))) {
      return {
        changes: [{ from: from - len, to: from }, { from: to, to: to + len }],
        range: EditorSelection.range(from - len, to - len),
      };
    }
  }
  const text = state.sliceDoc(range.from, range.to);
  const lead = /^(.)\1{0,2}/.exec(text), trail = /(.)\1{0,2}$/.exec(text);
  const inner = lead && trail && lead[1] === ch && trail[1] === ch ? Math.min(lead[0].length, trail[0].length) : 0;
  if (text.length >= 2 * len && present(inner)) {
    return {
      changes: { from: range.from, to: range.to, insert: text.slice(len, -len) },
      range: EditorSelection.range(range.from, range.to - 2 * len),
    };
  }
  return {
    changes: [{ from: range.from, insert: marker }, { from: range.to, insert: marker }],
    range: EditorSelection.range(range.from + len, range.to + len),
  };
}

// Balanced brackets, as in an image, may stay in a link label as they are.
function linkLabel(text) {
  const brackets = /\\[^]|[[\]]/g;
  let depth = 0;
  for (const [match] of text.matchAll(brackets)) {
    if (match === "[") depth++;
    else if (match === "]" && --depth < 0) break;
  }
  return depth ? text.replace(brackets, match => match.length > 1 ? match : "\\" + match) : text;
}

/** Turn one selection range into a link; the part still to be typed is selected. */
export function linkChange(state, selected) {
  const { from, to } = inside(state, selected, whitespace);
  const text = state.sliceDoc(from, to);
  if (/^(https?:\/\/|mailto:|www\.)\S+$/i.test(text)) {
    // Without a scheme, Markdown reads www.example.com as the name of a file.
    const address = /^www\./i.test(text) ? "https://" + text : text;
    return { changes: { from, to, insert: `[](${address})` }, range: EditorSelection.cursor(from + 1) };
  }
  const label = linkLabel(text) || "text";
  const url = from + label.length + 3;
  return {
    changes: { from, to, insert: `[${label}](url)` },
    range: text ? EditorSelection.range(url, url + 3) : EditorSelection.range(from + 1, from + 1 + label.length),
  };
}
