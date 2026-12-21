// Drives the shipped page in macOS's own WebKit, the engine Kladje uses there.
// The development server supplies the real Rust core; webview.swift the browser.
import assert from "node:assert/strict";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { createInterface } from "node:readline";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";

const ANSWER_LIMIT = 20000, SETTLE_LIMIT = 10000;
const here = name => fileURLToPath(new URL(name, import.meta.url));
// macOS key codes, with the characters AppKit gives these keys.
const KEYS = {
  ArrowLeft: [123, "\uf702"], ArrowRight: [124, "\uf703"], ArrowDown: [125, "\uf701"], ArrowUp: [126, "\uf700"],
};

async function freePort() {
  const probe = net.createServer();
  await new Promise((resolve, reject) => probe.once("error", reject).listen(0, "127.0.0.1", resolve));
  const { port } = probe.address();
  await new Promise(resolve => probe.close(resolve));
  return port;
}

/** Wait until `read` gives `expected`; past the limit, report the difference. */
export async function settles(read, expected, message = "the page reaches the expected state") {
  const end = performance.now() + SETTLE_LIMIT;
  let actual = await read();
  while (!isDeepStrictEqual(actual, expected) && performance.now() < end) {
    await delay(20);
    actual = await read();
  }
  // A message of its own would hide the difference between the two.
  if (!isDeepStrictEqual(actual, expected)) {
    assert.fail(`${message}\nexpected: ${JSON.stringify(expected)}\nactual:   ${JSON.stringify(actual)}`);
  }
}

export async function startPage() {
  if (process.platform !== "darwin") throw Error("The browser tests use WKWebView and need macOS.");
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "kladje-browser-"));
  const children = [];
  const stop = () => {
    for (const child of children) child.kill();
    fs.rmSync(tmp, { recursive: true, force: true });
  };
  process.once("exit", stop);
  try {
    const browser = path.join(tmp, "webview");
    const compiled = spawnSync("swiftc", [here("webview.swift"), "-o", browser], { encoding: "utf8" });
    if (compiled.status !== 0) throw Error("webview.swift: " + (compiled.stderr || compiled.error));

    const port = await freePort();
    // The server keeps its documents and settings in the temporary folder.
    const server = spawn("cargo", ["run", "--quiet", "--locked", "--manifest-path", here("../../src-tauri/Cargo.toml"),
      "--example", "devserver", "--", String(port)], { env: { ...process.env, TMPDIR: tmp }, stdio: ["ignore", "pipe", "inherit"] });
    children.push(server);
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.once("exit", code => reject(Error("The development server stopped with code " + code)));
      createInterface({ input: server.stdout }).on("line", line => line.includes("http://") && resolve());
    });

    const webview = spawn(browser, { stdio: ["pipe", "pipe", "inherit"] });
    children.push(webview);
    return new Page(webview, `http://127.0.0.1:${port}/`, stop);
  } catch (error) {
    stop();
    throw error;
  }
}

class Page {
  #webview;
  #address;
  #waiting = [];
  #documents = 0;

  constructor(webview, address, stop) {
    this.#webview = webview;
    this.#address = address;
    this.stop = stop;
    createInterface({ input: webview.stdout }).on("line", line => this.#waiting.shift()?.resolve(JSON.parse(line)));
    webview.stdin.on("error", () => {}); // The exit below says more.
    webview.once("exit", (code, signal) => {
      for (const { reject } of this.#waiting.splice(0)) reject(Error("The web view stopped: " + (signal ?? code)));
    });
  }

  async #send(command) {
    const answer = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error("No answer from the web view to " + command.do)), ANSWER_LIMIT);
      const done = settle => value => { clearTimeout(timer); settle(value); };
      this.#waiting.push({ resolve: done(resolve), reject: done(reject) });
      this.#webview.stdin.write(JSON.stringify(command) + "\n");
    });
    if (answer.error) throw Error(answer.error);
    return answer.value;
  }

  /** Run a function in the page. It cannot use variables from outside itself. */
  async evaluate(run, ...args) {
    return JSON.parse(await this.#send({ do: "evaluate", args,
      script: `return JSON.stringify(await (${run})(...args) ?? null)` }));
  }

  async #launch(request) {
    // Another query makes this a new page, as every window of the app is.
    const query = "?" + ++this.#documents;
    await this.#send({ do: "load", url: this.#address + query + "#" + encodeURIComponent(JSON.stringify(request)) });
    await settles(() => this.evaluate(() => window.__dev.log.some(([kind, detail]) => kind === "log" && detail === "ready")),
      true, "the page finishes starting");
  }

  /** Ask the Rust core directly, without a page that may be starting or leaving. */
  async #invoke(command, args) {
    const origin = this.#address.slice(0, -1);
    const response = await fetch(this.#address + "invoke/" + command,
      { method: "POST", headers: { Origin: origin }, body: JSON.stringify(args) });
    const { err } = await response.json();
    if (err) throw Error(command + ": " + JSON.stringify(err));
  }

  /** Store a document for this session and return its name. */
  async write(content) {
    const path = `note ${++this.#documents}.md`;
    await this.#invoke("write_file", { path, content, format: { encoding: "utf8", eol: "lf" }, expected: null });
    return path;
  }

  /** Start a window with this text in a file, as opening it from Finder does. */
  async open(content) {
    const path = await this.write(content);
    await this.#launch({ kind: "open", path });
    await settles(() => this.source(), content);
    return path;
  }

  /** Start a window with an untouched blank draft. */
  blank() { return this.#launch({ kind: "new" }); }

  /** Give the settings that a test may change the values of a new installation. */
  async reset() {
    for (const [key, value] of Object.entries({ focusParagraph: false, gutter: false, wrap: true })) {
      await this.#invoke("set_preference", { key, value });
    }
  }

  /** Choose a command in the native menu, which the page receives by its id. */
  menu(id) { return this.evaluate(id => { window.__dev.menu(id); }, id); }

  /** Press a named key a number of times. */
  async press(key, { times = 1, shift = false } = {}) {
    const [code, characters] = KEYS[key];
    for (let n = 0; n < times; n++) await this.#send({ do: "press", code, characters, shift });
  }

  async type(text) {
    for (const characters of text) await this.#send({ do: "press", code: 0, characters });
  }

  /** The source as the editor shows it. Short documents only: it draws what fits. */
  source() {
    return this.evaluate(() => Array.from(document.querySelectorAll("#editor-pane .cm-line"), line => line.textContent).join("\n"));
  }

  selectedText() { return this.evaluate(() => window.getSelection().toString()); }

  /** Select `text` with the keyboard, starting from the top of a new document. */
  async select(text) {
    const before = (await this.source()).split(text, 1)[0];
    await this.press("ArrowRight", { times: before.length });
    await this.press("ArrowRight", { times: text.length, shift: true });
    await settles(() => this.selectedText(), text, "the selection made with the keyboard");
  }

  /**
   * Right-click in the middle of an element. Gives what the page did with the
   * event, and the commands of the native menu if one opened.
   */
  async rightClick(selector) {
    const at = await this.evaluate(selector => {
      window.rightClick = null;
      window.addEventListener("contextmenu", event => {
        window.rightClick = { trusted: event.isTrusted, prevented: event.defaultPrevented };
      }, { once: true });
      const { x, y, width, height } = document.querySelector(selector).getBoundingClientRect();
      return { x: x + width / 2, y: y + height / 2 };
    }, selector);
    await this.#send({ do: "rightClick", ...at });
    await settles(() => this.evaluate(() => window.rightClick !== null), true, "the page receives the right-click");
    const event = await this.evaluate(() => window.rightClick);
    // A menu follows the event. Also leave some time for one that should not come.
    const end = performance.now() + (event.prevented ? 250 : SETTLE_LIMIT);
    let menus = [];
    while (!menus.length && performance.now() < end) {
      await delay(20);
      menus = await this.#send({ do: "takeMenus" });
    }
    return { ...event, menu: menus[0] ?? null };
  }
}
