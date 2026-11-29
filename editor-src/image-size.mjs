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

// A character reference, which Markdown and HTML both read as one character.
const REFERENCE = /^&(?:#[xX][0-9a-fA-F]{1,6}|#[0-9]{1,7}|[A-Za-z][A-Za-z0-9]{1,31});/;
const ATTRIBUTE_ESCAPES = {"&": "&amp;", "\"": "&quot;", "<": "&lt;", ">": "&gt;"};
const PUNCTUATION = /[!-\/:-@\[-`{-~]/;

/**
 * Markdown source text as an HTML attribute value with the same meaning:
 * backslash escapes become their character, character references stay as
 * they are, and other characters are escaped for a double-quoted attribute.
 */
function markdownToAttribute(text) {
  let out = "";
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "\\" && PUNCTUATION.test(text[i + 1] ?? "")) {
      i++;
      out += ATTRIBUTE_ESCAPES[text[i]] ?? text[i];
      continue;
    }
    const reference = c === "&" ? REFERENCE.exec(text.slice(i)) : null;
    if (reference) {
      out += reference[0];
      i += reference[0].length - 1;
      continue;
    }
    out += ATTRIBUTE_ESCAPES[c] ?? c;
  }
  return out;
}

/** An HTML attribute value as Markdown text with the same meaning. */
function attributeToMarkdown(value) {
  return value.replace(/&(quot|#34|#39|apos|amp);/g, (reference, name, offset) => {
    if (name !== "amp") return name === "quot" || name === "#34" ? "\"" : "'";
    // An & that would start a reference of its own stays written as &amp;.
    return REFERENCE.test("&" + value.slice(offset + reference.length)) ? reference : "&";
  });
}
const escapeAlt = text => text.replace(/[\\\[\]]/g, "\\$&");

/** A Markdown link destination in the form readers parse it. */
function markdownDestination(src) {
  const balanced = [...src].reduce((depth, ch) => depth < 0 ? depth : depth + (ch === "(") - (ch === ")"), 0) === 0;
  return /[\s<>]/.test(src) || !balanced ? "<" + src.replace(/[<>]/g, encodeURIComponent) + ">" : src;
}

const markdownTitle = title => ` "${title.replace(/["\\]/g, "\\$&")}"`;

// Both kinds of image keep their values as HTML attribute values, valid inside
// double quotes and with character references as written.
function readMarkdown(state, node) {
  const marks = node.getChildren("LinkMark");
  const close = marks.find(mark => state.sliceDoc(mark.from, mark.to) === "]");
  const url = node.getChild("URL");
  // Reference images keep their size with the definition, elsewhere.
  if (!close || !url || node.getChild("LinkLabel")) return null;
  let src = state.sliceDoc(url.from, url.to);
  if (src.startsWith("<") && src.endsWith(">")) src = src.slice(1, -1);
  const title = node.getChild("LinkTitle");
  const attributes = [
    ["src", markdownToAttribute(src).replace(/ /g, "%20")],
    ["alt", markdownToAttribute(state.sliceDoc(node.from + 2, close.from))],
  ];
  if (title) attributes.push(["title", markdownToAttribute(state.sliceDoc(title.from + 1, title.to - 1))]);
  return {kind: "markdown", from: node.from, to: node.to, attributes, width: null, selfClosing: false};
}

function readHtml(text, offset) {
  const inner = text.slice(4, text.endsWith("/>") ? -2 : -1);
  const attributes = [];
  for (const [, name, ...values] of inner.matchAll(ATTRIBUTE)) {
    const raw = values.find(value => value !== undefined);
    // A single-quoted value may hold a double quote; everything else stays as written.
    attributes.push([name.toLowerCase(), raw === undefined ? "" : raw.replace(/"/g, "&quot;")]);
  }
  const value = name => attributes.find(([key]) => key === name)?.[1] ?? null;
  if (value("src") === null) return null;
  return {kind: "html", from: offset, to: offset + text.length, attributes, width: value("width"),
    selfClosing: text.endsWith("/>")};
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
  let attributes = image.attributes.filter(([name]) => name !== "width");
  if (width !== null) {
    // The height follows the width, so a fixed height would distort the picture.
    attributes = [...attributes.filter(([name]) => name !== "height"), ["width", width]];
  } else if (attributes.every(([name]) => MARKDOWN_ATTRIBUTES.has(name))) {
    const value = name => attributes.find(([key]) => key === name)?.[1];
    const title = value("title");
    return `![${escapeAlt(attributeToMarkdown(value("alt") ?? ""))}](${markdownDestination(attributeToMarkdown(value("src")))}` +
      `${title == null ? "" : markdownTitle(attributeToMarkdown(title))})`;
  }
  return `<img ${attributes.map(([name, value]) => `${name}="${value}"`).join(" ")}${image.selfClosing ? " />" : ">"}`;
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
