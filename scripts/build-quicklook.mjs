// Build Kladje's Quick Look extension before Tauri bundles the app. Tauri then
// copies it into Kladje.app/Contents/PlugIns (bundle.macOS.files). The
// extension links Kladje's own renderer, built as a static library with the
// `quicklook` feature, so Finder shows Markdown as Kladje does.
//
// It is signed with APPLE_SIGNING_IDENTITY when that is set (with a secure
// timestamp, for notarization) and ad hoc otherwise. Other platforms skip it.
import {execFileSync} from "node:child_process";
import {mkdirSync, readFileSync, rmSync, writeFileSync} from "node:fs";
import path from "node:path";
import {fileURLToPath} from "node:url";

if (process.platform !== "darwin") process.exit(0);

const root = fileURLToPath(new URL("../", import.meta.url));
const tauri = path.join(root, "src-tauri");
const sources = path.join(tauri, "quicklook");
const work = path.join(tauri, "target", "quicklook");
const appex = path.join(work, "KladjeQuickLook.appex");
const config = JSON.parse(readFileSync(path.join(tauri, "tauri.conf.json")));
// An isolated test build with another identifier names it here; the extension
// identifier must start with the app's.
const identifier = process.env.KLADJE_QUICKLOOK_IDENTIFIER || config.identifier;
const version = config.version;
const run = (command, args, options = {}) => execFileSync(command, args, {stdio: "inherit", ...options});

// Tauri names the target it builds; a universal app needs both architectures.
const triple = process.env.TAURI_ENV_TARGET_TRIPLE || "";
const rust = triple.startsWith("universal") ? ["aarch64-apple-darwin", "x86_64-apple-darwin"]
  : triple.startsWith("x86_64-apple") ? ["x86_64-apple-darwin"]
  : triple.startsWith("aarch64-apple") ? ["aarch64-apple-darwin"]
  : [process.arch === "arm64" ? "aarch64-apple-darwin" : "x86_64-apple-darwin"];
const targetDir = process.env.CARGO_TARGET_DIR || path.join(tauri, "target");

rmSync(work, {recursive: true, force: true});
mkdirSync(path.join(appex, "Contents", "MacOS"), {recursive: true});
const slices = [];
for (const target of rust) {
  // Release code even for debug apps: a preview should open quickly.
  run("cargo", ["rustc", "--release", "--lib", "--locked", "--features", "quicklook",
    "--crate-type", "staticlib", "--target", target], {cwd: tauri});
  const arch = target.startsWith("aarch64") ? "arm64" : "x86_64";
  const slice = path.join(work, `KladjeQuickLook-${arch}`);
  run("xcrun", ["swiftc", "-module-name", "KladjeQuickLook", "-parse-as-library", "-application-extension", "-O",
    "-target", `${arch}-apple-macos13.0`, "-import-objc-header", path.join(sources, "kladje_quicklook.h"),
    path.join(sources, "PreviewProvider.swift"), path.join(targetDir, target, "release", "libkladje.a"),
    "-framework", "QuickLookUI", "-framework", "UniformTypeIdentifiers",
    "-Xlinker", "-e", "-Xlinker", "_NSExtensionMain", "-Xlinker", "-dead_strip", "-o", slice]);
  slices.push(slice);
}
const executable = path.join(appex, "Contents", "MacOS", "KladjeQuickLook");
run("lipo", ["-create", ...slices, "-output", executable]);
writeFileSync(path.join(appex, "Contents", "Info.plist"), readFileSync(path.join(sources, "Info.plist"), "utf8")
  .replaceAll("@IDENTIFIER@", identifier).replaceAll("@VERSION@", version));

// Quick Look runs extensions only in the App Sandbox, so the entitlements
// travel with the signature. Tauri signs the app around it without --deep.
const identity = process.env.APPLE_SIGNING_IDENTITY;
const developerId = identity?.startsWith("Developer ID Application: ");
run("codesign", ["--force", "--options", "runtime", ...(developerId ? ["--timestamp"] : []),
  "--entitlements", path.join(sources, "QuickLook.entitlements"), "--sign", developerId ? identity : "-", appex]);
run("codesign", ["--verify", "--strict", appex]);
console.log("Built", appex, "for", rust.join(" and "));
