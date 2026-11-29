// Image size. A Markdown image always fills the page up to its own size, so a
// chosen width is written as an HTML <img> with a width, and choosing the
// original size turns a plain <img> back into Markdown.
import { ensureSyntaxTree } from "@codemirror/language";

/** Menu command → the width it writes, or null for the original size. */
export const IMAGE_SIZES = {
  image_size_25: "25%", image_size_50: "50%", image_size_75: "75%", image_size_100: "100%",
  image_size_original: null,
};

const TAG = /<img\b(?:[^>"']|"[^"]*"|'[^']*')*>/gi;
const ATTRIBUTE = /([^\s"'<>\/=]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+)))?/g;
// Attributes a Markdown image can express. Anything else keeps the HTML.
const MARKDOWN_ATTRIBUTES = new Set(["src", "alt", "title"]);

const ENTITIES = {amp: "&", lt: "<", gt: ">", quot: "\"", apos: "'", nbsp: "\u00a0"};
const unescapeHtml = text => text.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (entity, name) => {
  if (name[0] === "#") {
    const code = name[1] === "x" || name[1] === "X" ? parseInt(name.slice(2), 16) : parseInt(name.slice(1), 10);
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : entity;
  }
  return ENTITIES[name.toLowerCase()] ?? entity;
});
const escapeAttribute = text => text.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const unescapeMarkdown = text => text.replace(/\\([!-\/:-@\[-`{-~])/g, "$1");
const escapeAlt = text => text.replace(/[\\\[\]]/g, "\\$&");

/** A Markdown link destination in the form readers parse it. */
function markdownDestination(src) {
  const balanced = [...src].reduce((depth, ch) => depth < 0 ? depth : depth + (ch === "(") - (ch === ")"), 0) === 0;
  return /[\s<>]/.test(src) || !balanced ? "<" + src.replace(/[<>]/g, encodeURIComponent) + ">" : src;
}

function markdownTitle(title) {
  return title == null ? "" : ` "${title.replace(/["\\]/g, "\\$&")}"`;
}

function readMarkdown(state, node) {
  const marks = node.getChildren("LinkMark");
  const close = marks.find(mark => state.sliceDoc(mark.from, mark.to) === "]");
  const url = node.getChild("URL");
  // Reference images keep their size with the definition, elsewhere.
  if (!close || !url || node.getChild("LinkLabel")) return null;
  let src = state.sliceDoc(url.from, url.to);
  src = src.startsWith("<") && src.endsWith(">") ? src.slice(1, -1) : unescapeMarkdown(src);
  const title = node.getChild("LinkTitle");
  return {
    kind: "markdown", from: node.from, to: node.to,
    src, alt: unescapeMarkdown(state.sliceDoc(node.from + 2, close.from)),
    title: title ? unescapeMarkdown(state.sliceDoc(title.from + 1, title.to - 1)) : null,
    attributes: [], width: null, selfClosing: false,
  };
}

function readHtml(text, offset) {
  const inner = text.slice(4, text.endsWith("/>") ? -2 : -1);
  const attributes = [];
  for (const [, name, ...values] of inner.matchAll(ATTRIBUTE)) {
    const raw = values.find(value => value !== undefined);
    attributes.push([name.toLowerCase(), raw === undefined ? "" : unescapeHtml(raw)]);
  }
  const value = name => attributes.find(([key]) => key === name)?.[1] ?? null;
  if (value("src") === null) return null;
  return {
    kind: "html", from: offset, to: offset + text.length,
    src: value("src"), alt: value("alt") ?? "", title: value("title"),
    attributes, width: value("width"), selfClosing: text.endsWith("/>"),
  };
}

/**
 * The image at `position` (the cursor by default): an inline Markdown image or
 * an HTML <img>. Null elsewhere, including reference images and code.
 */
export function imageAt(state, position = state.selection.main.head) {
  const line = state.doc.lineAt(position);
  const tree = ensureSyntaxTree(state, line.to, 80);
  if (!tree) return null;
  for (const side of [1, -1]) {
    for (let node = tree.resolveInner(position, side); node; node = node.parent) {
      if (node.name === "Image") return readMarkdown(state, node);
      if (node.name === "HTMLTag" || node.name === "HTMLBlock") {
        const text = state.sliceDoc(node.from, node.to);
        for (const match of text.matchAll(TAG)) {
          const from = node.from + match.index;
          if (position >= from && position <= from + match[0].length) return readHtml(match[0], from);
        }
        break;
      }
    }
  }
  return null;
}

/** The size commands that would change this image. */
export function imageMenuActions(image) {
  return Object.keys(IMAGE_SIZES).filter(command => IMAGE_SIZES[command] !== image.width);
}

/** The text of `image` at `width`, or at its original size for null. */
export function writeImage(image, width) {
  let attributes = image.kind === "html" ? image.attributes.filter(([name]) => name !== "width")
    : [["src", image.src], ["alt", image.alt], ...(image.title == null ? [] : [["title", image.title]])];
  if (width !== null) {
    // The height follows the width, so a fixed height would distort the picture.
    attributes = [...attributes.filter(([name]) => name !== "height"), ["width", width]];
  } else if (attributes.every(([name]) => MARKDOWN_ATTRIBUTES.has(name))) {
    const value = name => attributes.find(([key]) => key === name)?.[1];
    return `![${escapeAlt(value("alt") ?? "")}](${markdownDestination(value("src"))}${markdownTitle(value("title") ?? null)})`;
  }
  const written = attributes.map(([name, value]) => {
    const encoded = name === "src" && image.kind === "markdown" ? value.replace(/ /g, "%20") : value;
    return `${name}="${escapeAttribute(encoded)}"`;
  });
  return `<img ${written.join(" ")}${image.selfClosing ? " />" : ">"}`;
}

/**
 * A transaction spec that gives the image at `position` the size of `command`,
 * or null when there is no image there or the size would not change.
 */
export function resizeImage(state, command, position) {
  if (!Object.hasOwn(IMAGE_SIZES, command)) return null;
  const image = imageAt(state, position);
  if (!image || !imageMenuActions(image).includes(command)) return null;
  const insert = writeImage(image, IMAGE_SIZES[command]);
  return {
    changes: {from: image.from, to: image.to, insert},
    selection: {anchor: image.from},
    scrollIntoView: true,
    userEvent: "input.format",
  };
}
