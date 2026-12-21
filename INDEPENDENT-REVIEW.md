# Independent review of Kladje

Reviewed on 21 December 2026, at version 0.8.0 (`3eef98f`). The fixes described here are in the working tree on top of that commit.

## Summary

Kladje is in good shape. Its core promise is that you can close a window and know where every edit went. Careful code backs that up: staged and flushed saves, version checks before every overwrite, recovery drafts, a sanitizer with a strict content policy, and an unusually broad test suite.

The review still found one way to lose sight of unsaved work, and it was easy to reach. On macOS, a right-click on the status bar or on empty preview space offered a single command: **Reload**. It replaced the text in the window with the file on disk, without a question. That is fixed, together with twelve other defects.

The largest remaining risks are not in the features but around them:

1. The editor bundle has no automated test in a real page. That is why Focus Mode could stop working after every document load without a failing test.
2. The Rust tests never run on Windows, although the riskiest code (atomic file replacement) is different there.
3. The new Files sidebar and the rule "one document per window" work against each other.

## What was fixed

Severity is about the effect on a user. Every fix has a regression test. The tests for F1, F4 to F6 and F8 to F13 were also run against the original code and fail there. F2, F3 and F7 are tested through new functions, so their tests cannot run on it. Those three problems were reproduced in the running app or page first. The numbered-list part of F7 has no automated test (see R1).

| # | Severity | Problem | Fix |
| --- | --- | --- | --- |
| F1 | High | **Reload discarded unsaved text.** WebKit's own context menu offers Reload wherever it finds no text, link or image. The text survived only in a recovery draft, which was not offered until the next start. WebView2 also reloads on F5 and Ctrl+R by default. | The menu no longer opens where it could only offer Reload, and those keys do nothing. Copy, Look Up, link, image and editor menus are unchanged. |
| F2 | High, rare | **A page that restarts did not get its document back.** Tauri reloads the page by itself after a WebKit crash. The window then showed the most recent document, and its own draft stayed hidden. | A window whose page loads again gets its own file back and offers its draft at once (`Document::restart`). |
| F3 | Medium | **Focus Mode and centered typing stopped working after a document loaded.** With Focus Mode on, the entire text was dimmed. | Editor options now survive loading another text (`editor-src/adjustable.mjs`). |
| F4 | Medium | **Importing a Word file changed its text.** `$5/month or 6$` became a formula, `x~1 and y~2` became subscript, `&copy;` became ©. | These characters are escaped on import. |
| F5 | Medium, rare | **A damaged recent-documents file made every open report an error**, and Clear Recent Documents could not repair it. | A damaged list starts again. Clearing never reads the old list. |
| F6 | Medium | **Changes by other programs were noticed late** for documents opened through a symbolic link, up to 15 seconds. | Both the link's folder and the real folder are watched. |
| F7 | Medium | **Formatting commands wrote broken Markdown.** Bold on a selection with a trailing space or line break gave literal asterisks. Links broke on `]` and on `www.` addresses. Numbered lists skipped numbers at blank lines. | New rules in `editor-src/inline-wrap.mjs`. |
| F8 | Medium | **Two running copies overwrote each other's settings and recent documents.** This mainly concerns Windows, where every start is a new process. | Both files are read again before each change. |
| F9 | Low | **A false conflict question** after Git or a sync tool put back a file with the same content. | Identical content becomes the new baseline. |
| F10 | Low | **Opening a file from a blank window left the empty window behind.** | An untouched blank draft makes way for the file. The guide describes this. |
| F11 | Low | The sidebar button always reopened Outline, even if you were using Files. | It returns to the page you used last. |
| F12 | Low | Rename and Move produced a wrong path for files in the root of a volume (`/`, `C:\`). | The root keeps its separator. |
| F13 | Low | A code block around text that contains a fence ended too early. Headings with `$`, `~`, `^` or `==` were formatted in a generated table of contents. | A longer fence, and complete escaping. |

Unused functions were also removed from the editor's interface.

### Behavior that is deliberately different now

- Right-clicking empty space or a control opens no menu.
- **File → Open** from an untouched blank window opens the file in that window.
- The sidebar button remembers Files or Outline while the window is open.

## Recommendations

None of these are implemented. The larger ones need a product decision. The small ones were left out to keep this change easy to review.

### Do first

| # | Recommendation | Impact | Effort |
| --- | --- | --- | --- |
| R1 | **Test the real editor bundle in a real page.** The 132 lifecycle tests replace the DOM and the editor with stand-ins. A dozen tests in WebKit against the existing development server would cover loading, Focus Mode, formatting and context menus. | High | Medium |
| R2 | **Run the Rust tests on Windows in CI.** Windows and Linux are only compiled today. Expect some tests to need changes for paths and links. | High | Small to medium |
| R3 | **Decide how Files relates to windows.** Clicking a file opens another window, without the sidebar. Browsing five notes leaves five windows. Suggestion: a click opens in the current window when it has no unsaved edits, and ⌘-click opens a new one. | High | Medium |
| R4 | **Allow one running copy on Windows.** F8 narrows the problem, but two processes can still open and edit the same file without knowing of each other. The conflict only shows once one of them saves. | High on Windows | Small to medium |

### Worth planning

| # | Recommendation | Impact | Effort |
| --- | --- | --- | --- |
| R5 | **Restore all windows at launch.** Only the last document returns now. The saved places and window bounds already exist. | High | Medium |
| R6 | **Do not hold the global document lock during disk access.** `Documents::write` keeps it while saving, so a slow network drive can stall every window. | Medium | Medium |
| R7 | **Preselect the next document in Quick Open.** The current document comes first, so pressing Enter right away does nothing useful. | Medium | Small |
| R8 | **Let folder search ignore accents**, as Quick Open does. `cafe` should find `café`. | Medium | Small |
| R9 | **Give Files and Outline a shortcut, and accept a dropped folder.** Dropping a folder reports an error today. | Medium | Small |
| R10 | **Split `ui/app.js`.** It is one function of about 3,700 lines. Recovery, disk changes and saving are the best first candidates, since they carry the most risk. Do R1 first. | Medium | Large |
| R11 | **Define menus once.** Commands, titles and shortcuts are repeated in `main.rs`, `editor_context_menu.rs` and `app.js`. | Medium | Medium |

### Small or low priority

| # | Recommendation | Impact | Effort |
| --- | --- | --- | --- |
| R12 | Import, New from Template and Markdown Guide still leave a blank window behind. | Low | Small |
| R13 | HTML import does not escape `^` and `==`. Text such as `2^3 and 2^4` becomes superscript. | Low | Small |
| R14 | The native menu on a preview link has **Open Link**, which the navigation guard in `main.rs` blocks, so it should do nothing. Remove it or route it through the normal link handling. | Low | Small |
| R15 | The word count includes markup. Ticking a task adds a word, and an address counts as several. The guide documents this, but writers with a word limit will expect prose only. | Low | Small |
| R16 | Word export ignores `<!-- pagebreak -->`, which print does support. | Low | Small |
| R17 | Moving a document onto a name with older versions deletes those versions. Keep both sets. | Low | Small |
| R18 | Three dependencies are unmaintained: `bincode`, `yaml-rust` and `chrono`. There are no known vulnerabilities. | Low | Watch |
| R19 | Add `cargo clippy` to CI. Three style notes remain, all older than this review. | Low | Small |
| R20 | Merge the release changes back to `main`. The 0.8.0 release branch has its own version of `verify.yml` and a Windows smoke test that `main` lacks. | Medium | Small |

## Product direction

**Make the core promise visible.** Kladje's real distinction is invisible: it knows whether your text is in the file, in a draft, in an older version or in conflict. One small panel behind the status dot could answer "where is my text?" with the last save, the draft, the versions and the disk state, each with its action. The data already exists. This would set Kladje apart more than extra formatting features would.

**Stay small elsewhere.** Leaving out plugins, accounts, a vault and WYSIWYG is right. The sidebar is the point where Kladje could drift into being a vault application. R3 is therefore a product decision and not a layout detail.

**Check links across a folder.** Check Document already handles one file. Doing it for the open folder, and offering to repair links after Rename or Move, would help people with a folder of notes and needs no index.

**Language.** The interface is English only. That is a fair choice, but texts are spread over JavaScript, HTML and Rust. If translation is ever a goal, new text should be collected in one place from now on.

## Assessment by area

| Area | Judgment |
| --- | --- |
| Architecture | Sound. Rust owns files and window bindings, the page owns text. The page has outgrown its single file (R10). |
| Data safety | The strongest part. F1 and F2 were gaps at the edge of the page, not in the storage code. |
| Security | Strong. Sanitized output, strict content policy, consent for remote images, a navigation guard, signed and checked updates. No vulnerability found. |
| Performance | Good, see below. No change needed. |
| Reliability | Good. The defects found came from unusual circumstances: links, damaged files, two copies. |
| UI and UX | Calm and consistent. Weakest where windows and the sidebar meet (R3, R5). |
| Accessibility | Good structure: named regions and controls, visible focus, focus returns after dialogs, contrast tests. Not tried with a screen reader. |
| Tests | Broad and fast, with one blind spot (R1) and one platform gap (R2). |

Time to render a complete preview in Rust, measured with the project's own benchmark on an Apple M4:

| Document | Preview |
| --- | ---: |
| 256 KiB | 18 ms |
| 1 MiB | 73 ms |
| 4 MiB | 288 ms |
| 16 MiB | 1,169 ms |

## Verification

| Check | Result |
| --- | --- |
| `npm test` | 182 of 182 pass (172 before) |
| `cargo test --all-targets --locked` | 133 pass, 3 skipped by design |
| `scripts/test-exfat.sh` | Passes |
| Rust 1.90 check, all targets | Passes |
| Type check for Windows (`x86_64-pc-windows-msvc`) | Passes, with a stand-in for the resource compiler |
| Editor bundle rebuilt from source | Identical to `ui/vendor/editor.js` |
| `npm audit`, RustSec advisories, licenses | No vulnerabilities, 3 maintenance notices |
| `cargo fmt --check` | Clean |

Checked by hand:

- In a separate macOS test copy with its own profile: losing text on reload before the fix, getting it back after the fix, recovery after a forced stop, and the reuse of a blank window.
- In WebKit: the context menu at 17 places before the fix, and at 10 of them after it.
- In the development server: formatting, Focus Mode, both themes, a 640-pixel window and keyboard focus.

## Limits of this review

- **Windows and Linux were not run.** That F5 and Ctrl+R reload the page on Windows follows from the defaults of WebView2 and Tauri. It was not observed.
- **The reload was triggered from a script**, which does what the menu command does. The menu command itself was seen in WebKit but not clicked in the app. A real WebKit crash was not provoked.
- **No screen reader, input method or right-to-left text** was tried.
- **The update path was read, not run.** The same goes for signing, notarization, the Homebrew workflow and the Quick Look extension in Finder.
- **F6 is proven by a test of the watcher**, not by watching the app respond.
- **Exported Word files were not opened in Word.**
- F8 narrows the race between two processes but does not remove it (R4).
