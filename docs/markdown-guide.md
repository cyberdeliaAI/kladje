# Markdown Guide

Write on the left, read on the right. This page shows everything Kladje understands — edit it freely, it is only a copy. You can always get it back from **Help → Markdown Guide**.

## Text

Press Enter twice for a new paragraph. By default, Kladje shows a single Return inside a paragraph as a line break in the preview, PDF, HTML export, and formatted copies. Turn off **Show a single Return as a line break** in **Settings → Preview** to let the lines flow together, as they do in GitHub’s Markdown files. Inside a paragraph you can use *italic*, **bold**, ***both***, ~~strikethrough~~, ==highlight==, `inline code`, H~2~O and x^2^.

A line ending in a backslash\
always keeps its line break, in Kladje and in other Markdown readers.

## Links and images

[A link](https://commonmark.org "with a title"), a bare address like https://example.com, and a [reference link][ref].

Use **Format → Insert Local Image** or drop a PNG, JPEG, GIF or WebP. Save an untitled document first so Kladje can use a relative path. When a picture is outside the document folder, you can copy it beside the Markdown file. Replace the selected description with meaningful alt text. The result looks like `![A map of the route](map.png)`.

To change the size of an image, right-click it in the source or place the cursor on it and choose **Format → Image Size**. A percentage writes an HTML `<img>` with a `width`, so the height follows. **Original Size** turns a plain `<img>` back into Markdown.

HTTPS images require permission in **View → Remote Images for This Document**. An unavailable image shows its description. Standalone HTML embeds supported local images so the exported file can move. **File → Export → Word Document…** writes a .docx with Word's own styles for headings, quotes, lists and tasks, code, tables and footnotes, so the document keeps working in Word and similar programs. Local PNG, JPEG and GIF pictures and drawn diagrams are embedded; formulas come out as their LaTeX text. PDF uses the current rendered document, including when only the editor is visible. In **Settings → Preview**, choose dark colors for HTML and PDF independently of the editor. **Settings → Preview → Style sheet** adds a CSS file of your own to the preview, PDF and HTML export. Its rules apply to the document only; `body` means the document, and rules written for `.markdown-body` keep working. Kladje reads the file again when you return to the window. Fonts and images in it must be `data:` URLs, because nothing in the sheet may load from elsewhere. On macOS you can also include page numbers, the document title and the print date.

**File → Export → Markdown with Images (ZIP)…** bundles the editable text with the local PNG, JPEG, GIF and WebP files it uses, keeping their relative paths. Online images remain links. If a link starts with `../`, copy that picture into a folder beside the Markdown file and update the link before exporting. Word export preserves inline underlining written as `<u>text</u>`.

**View → Check Document** lists missing local files and images without a description by line number. Save the document to check relative paths. The check stays inside its folder and skips web addresses. A separate section flags syntax that other readers may display differently, such as Mermaid, math and inline underlining.

Relative Markdown links can include a section, as in `[Notes](meeting%20notes.md#decisions)`. A second heading with the same name gets the suffix `-1`. External links open with the system handler.

Use **⌘1–⌘6** on macOS for heading levels and **⌘⌥0** for a paragraph. **⌘0** restores default text size. Tab to the splitter, resize with the arrow keys, press Enter to center it or Escape to return to the source. In the editor, Escape followed by Tab moves keyboard focus out of the writing area. In Find and Replace, use Tab or Shift-Tab to move between fields, options and buttons. Space activates a focused button.

[ref]: https://github.github.com/gfm/

## Lists

Press Enter to continue a list. Press Enter on an empty item to leave the list.

- Bullets start with a dash
- Indent to nest
    - like this
    - and this
- Back at the first level

1. Numbered lists
2. Count for you
3. In the preview

- [x] Task lists
- [ ] Show checkboxes

Term
: Definition lists pair a term with its explanation.

## Quotes and callouts

> A quote starts with a greater-than sign.
> It can span several lines.

> [!NOTE]
> Callouts are quotes with a label: NOTE, TIP, IMPORTANT, WARNING or CAUTION.

> [!WARNING]
> Use them sparingly.

## Code

Fenced code in JavaScript, TypeScript, HTML, CSS, Python, Rust, shell and YAML has syntax coloring in the editor.

```rust
fn main() {
    let name = "Kladje";
    println!("Hello from {name}!");
}
```

```json
{ "light": true, "fast": true, "bells": 0 }
```

## Tables

To turn copied spreadsheet rows into a table, enable **Paste spreadsheet cells as a Markdown table** in Settings and paste on an empty line. The first row supplies the column headings. Use Paste as Plain Text to keep the tabs.

| Shortcut | Action | Notes |
| :-- | :-- | --: |
| Ctrl/Cmd + B | Bold | toggles |
| Ctrl/Cmd + K | Link | selection becomes the text |
| Ctrl/Cmd + Alt + 1 / 2 / 3 | Editor, both, preview | or the buttons bottom right |

## Math

Inline math sits between dollar signs: $e^{i\pi} + 1 = 0$. Display math gets its own block:

$$
\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}
$$

## Diagrams

A fenced code block tagged `mermaid` is drawn as a diagram in the preview, in PDF and in exported HTML:

```mermaid
flowchart LR
  Idea --> Draft --> Review{Ready?}
  Review -->|yes| Publish
  Review -->|not yet| Draft
```

Flowcharts, sequence, class, state and entity diagrams, Gantt charts, pie charts and the other [Mermaid](https://mermaid.js.org) diagram types work. If a diagram cannot be drawn, its text stays visible with a short reason below it. Choose **Enlarge diagram…** to zoom, drag or scroll around, or fit the diagram to the window. Double-click a diagram in the preview to go to its source. Other Markdown readers that do not know Mermaid show the same block as code.

## Footnotes and more

Footnotes keep the text clean.[^1] Emoji shortcodes work too :sparkles:, and so does a little HTML such as <kbd>Ctrl</kbd> + <kbd>S</kbd>.

<details>
<summary>Collapsible section</summary>

Hidden until opened.

</details>

[^1]: The note itself can live anywhere in the document.

## Returning to your writing

**File → New** (⌘N on macOS, Ctrl+N elsewhere) opens an editable draft, even if you were reading in Preview Only. Start typing, then press ⌘S or Ctrl+S to choose a name and a folder. **File → Open** opens a file in its own window. An untouched blank draft makes way for the file instead. Opening a file that is already open brings its window forward. On macOS, **File → New Tab** (⌘T) opens a document in the current native tab group. **Window → Move Tab to New Window** detaches it.

**Close Window** (⌘W on macOS) asks about changes in that window. **Quit** asks about each unsaved document. Cancel keeps all windows and their edits available. A Save you already approved stays on disk. After an unexpected exit, choose **Restore** for each draft you want to reopen.

**File → Open Recent** remembers ten documents on this device. Choose **Clear Recent Documents** to forget their paths and saved places. If a file moved, choose **Locate…** when you reopen it. An unchanged document restores its last saved editing position.

On macOS 13 or later, select a Markdown file in Finder and press Space to see it as Kladje renders it, in light or dark. Diagrams show their source there, and pictures appear when Quick Look lets the preview read them.

Choose **File → Quick Open** (⌘⇧O on macOS, Ctrl+Shift+O elsewhere) to find open documents, recent documents and files beside the current document. Type part of a name or folder path. You can skip letters, so `tdjrn` finds *Tide journal.md*. Select a result with the arrow keys or a click to see a formatted preview of the start of the saved document. Press Enter or double-click to open it. An open document is brought forward with its edits.

On macOS and Windows, Quick Open keeps files marked as online only in the results. Open one to download it. If a local document includes an online-only image, the preview skips that image.

Choose **View → Command Palette** (⇧⌘P on macOS, Ctrl+Shift+P elsewhere) to run any menu command by typing part of its name or menu, such as `table row` or `focus`. Each command shows its shortcut, and switches such as Focus Mode show when they are on.

**Edit → Go to Line** (⌥⌘G or Ctrl+G) takes you to a line in the source. **Edit → Select Next Occurrence** (⌘D or Ctrl+D) selects the word under the cursor. Press it again to add the next match to the selection, then type to edit all selected matches together.

### Files and folder search

Choose **View → Files** to browse the current document’s folder. **File → Open Folder** lets you choose another folder, even in a new draft. Switch between **Files** and **Outline** at the top of the sidebar. Click a folder to look inside, use the back arrow to go up, or click a file to open it. The refresh button picks up changes made elsewhere.

**Edit → Find in Folder** (⇧⌘F or Ctrl+Shift+F) searches the saved text of Markdown and plain text files in the displayed folder and its subfolders. Click a matching line to jump to it, or use the arrow keys and Enter. Clear the search to browse again. If a file has unsaved edits, the line may have moved. Use **Find and Replace** to search the current edits.

Search runs locally without an index. It skips hidden files, links, common build and dependency folders, and files over 4 MiB. On macOS and Windows it also skips files and subfolders marked as online only. It shows up to 500 matching lines. If you see **Limit reached**, open a smaller folder or narrow the search.

### Navigating the document

Press **⌘⇧J** on macOS (Ctrl+Shift+J elsewhere) to search headings. Type part of a heading, press the down arrow to select a match, and press Enter to jump. Escape returns to the document.

Use **View** or **Settings** to toggle line numbers, wrapping or a narrower writing width. The footer counts Unicode code points and word-like segments of Markdown source. A document above 262,144 UTF-16 code units shows its line count first and its totals once a background count finishes. **Format → Table → Add Row Below** adds an empty row with the same number of columns.

## Large documents

Kladje times each preview update. While an update stays short, the preview follows your typing. In a larger document it updates when you pause typing, and in a very large one when you choose **View → Refresh Preview** (⌘⌥R, or Ctrl+Alt+R). A note in the corner of the preview says which applies and offers the same refresh. On an Apple M4 the preview stays live up to about 2 MiB of mixed Markdown and updates on a pause up to about 10 MiB. **Export → PDF / Print** renders the whole document first at any size that opens, and says so while it prepares.

## Saving automatically

Kladje saves when you press **⌘S**. To have it save for you, turn on **Save automatically** in **Settings**. A document that already has a file is then saved two seconds after you stop typing, when you switch to another window, and when you close it. A new document still needs a first Save to give it a name.

Autosave never asks a question. If the file changed on disk, or a save would need a decision about encoding or line endings, the footer explains why it paused. Use **Save** or **Save As** to settle it. If you open **Compare with Disk** while a save is pending, Kladje retries after you close the comparison.

## Reusing writing and images

**File → New from Template** copies the text of a local Markdown or plain-text file into a new, unsaved draft. Save it where you want the new document. Relative image links resolve beside the saved draft.

Paste a clipboard image into the source editor and confirm **Save Image**. For an untitled draft, first choose where to save the document. Kladje stores a new PNG, JPEG, GIF or WebP of up to 4 MiB in the adjacent `assets/` folder and selects the image description. Undo removes the link. The image remains in the folder, so other documents can still use it. Move that folder with the document.

Choose **File → Compare with Disk** to see your text and the saved file side by side. Changed lines are tinted, the changed words inside them are marked, and long unchanged stretches fold away. **Next Change** and **Previous Change** step through the differences. You can select and copy from either side, and neither side can be edited. Closing the comparison returns to your edits. Save As keeps a separate copy if you want to keep both versions. Comparison ignores line-ending and encoding differences and supports up to 512 KiB on disk and 524,288 UTF-16 code units in the editor.


## Writing shortcuts

The formatting bar along the bottom of the source has headings, a task, lists and callouts, bold, italic, highlight, link, table and image, and more under the last button. Bold and italic show as active when they apply at the cursor or throughout the selection. **More Formatting** shows the state of strikethrough and inline code. Arrow keys move along the bar; the Up arrow opens a button's menu. Hide it with **View → Formatting Bar** (⌥⌘B) or in **Settings**.

**Format** also inserts a footnote (⌥⌘F), which takes the next free number and starts its text at the end of the document, a callout, inline or block math, and today's date. **Format → Table of Contents** inserts a list of links to the headings between `<!-- toc -->` and `<!-- tocstop -->`. Choose it again to bring the list up to date; other Markdown tools recognize the same markers. **File → Version History…** lists earlier saved versions of the document. Choose one to compare it with the window, then **Restore This Version** to bring its text back; Undo reverses that and nothing is saved until you save. Kladje keeps these versions in its own folder, never beside your files, and **Settings → General** turns them off or removes them all. **File → Rename…**, **Move To…** and **Duplicate** work on the open document. Rename and Move To never replace another file and keep unsaved edits in the window; Duplicate opens a copy of the text as it is now.

Use **Kladje → Settings…** (⌘,) on macOS or **File → Settings…** on other desktops. **General** covers saving and pasting, **Editor** the formatting bar, layout and focus, **Preview** line breaks, scrolling and preview buttons, **Appearance** the theme, text size and a monospaced or proportional editor font, and **Updates** the daily check for a new version on GitHub. Normal paste keeps plain text by default. With URL paste enabled, select a label and paste an HTTP or HTTPS address. With rich-text conversion enabled, paste formatted content to insert Markdown. Shift with the platform’s plain-paste shortcut bypasses these conversions. **Edit → Copy as Formatted Text** puts both Markdown source and formatted HTML on the clipboard, for a selection of up to 4 MiB.

Type `/table` or `/mermaid` on its own line and press Tab to insert a starter block. The first label is selected for editing.

Use **View → Show Preview Buttons** to show or hide **Edit Table…** and **Enlarge diagram…** above tables and diagrams. The same switch is in **Settings → Preview**. If you close the window or quit while editing a table, Kladje asks whether to apply those edits, discard them or cancel closing.

Choose **Edit Table…** above a preview table or from **Format → Table** with the cursor in a table. Tab between cells, or use the Row and Column menus to add, move or delete them. **Apply** writes the grid back as aligned Markdown in a single undo step. **Cancel** discards your changes. You can also right-click a table in the source and choose **Table → Edit Table…** or **Table → Tidy Table**.

Use Tab and Shift-Tab to select adjacent GFM table cells. Tab in the final table cell adds a blank row. **Format → Table** adds rows above or below and columns before or after the cursor, moves a row, aligns a column, deletes a row or column, and **Tidy Table** pads the columns so the source lines up. Choose **Format → Fold or Unfold at Cursor** on a heading, or **Fold All** and **Unfold All**. **⌘E** opens Find with the current selection; **⌘⇧C** toggles inline code. Fenced JavaScript, TypeScript, HTML and CSS have editor syntax colors. A closed initial frontmatter block stays in the file and is excluded from the prose word total.

Click a standard list checkbox in the preview or focus it and press Space to change its Markdown marker. Undo restores it. Checkboxes stay read-only in exports, tables and documents containing raw HTML. The status bar shows the encoding and line endings of the current document. Optional reading time uses 200 words per minute.

Choose **View → Document Outline** to see headings beside your document. The sidebar button at the bottom right reopens the page you used last, Files or Outline.

The sidebar stays on the left even in a narrow window. Click the **pin** next to the close button to switch to a floating panel. Click it again to pin the panel to the left. Kladje remembers the choice for both Files and Outline.

Headings are indented by level. The sidebar marks your current section. Click a heading to jump there, or double-click it in the floating panel. You can also filter headings and press Enter. Use the arrow beside a heading or the Left and Right keys to fold and unfold its subheadings. Close the panel with the close button or Escape.

Choose **View → Focus Mode** (⌥⌘P on macOS, Ctrl+Alt+P elsewhere) to emphasize the current paragraph. **Settings → Editor** also lets you keep the caret centered while you type. Both options start off. You can still scroll through the document and use Find.

Standalone HTML exports recognize a simple, single-line `title` and `lang` at the top level of initial frontmatter. For example, `lang: nl-BE` sets the document language. An omitted or unsupported title uses the first level-one heading, then the filename. Put `<!-- pagebreak -->` on a line between paragraphs to start a new printed page.


### Changes from another application

Kladje watches the open file for external edits. A clean document reloads when its window is active. If you have unsaved changes, **Keep Edits** preserves your draft and pauses automatic saving. Use **File → Compare with Disk** to review the differences or **Save As** to keep a separate copy. A missing file stays open for recovery.

If another program writes during an exFAT save, **Save My Version Separately…** saves your editor text in a new folder beside the file. You continue editing the copy, so relative image and link paths resolve from that folder. **Keep Editing** keeps your draft and its recovery. If autosave detects this conflict, press **Save** to see the choice.

## Keeping Kladje up to date

Choose **Check for Updates…** from the **Kladje** menu on macOS or the **Help** menu on Windows. If you installed Kladje, choose **Download Update** and then **Install and Restart**. If you run Kladje from the Windows ZIP, choose **Download from GitHub**, close Kladje and extract the new ZIP. Open the new `Kladje.exe` and keep `README-ZIP.txt` in the same folder.
