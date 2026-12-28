# Kladje release notes

[All releases and downloads](https://github.com/cyberdeliaAI/kladje/releases) · [Latest release](https://github.com/cyberdeliaAI/kladje/releases/latest)

Each release page contains the full changelog and its installation files.

## 0.8.2

**Keep your outline beside your writing.** Files and Outline now stay on the left even when you make the window narrower. Click the pin beside the close button to switch to a floating panel. Click it again to dock the panel on the left. Kladje remembers your choice for both tabs.

**Kladje for Windows is out of preview.** The installer and ZIP now have shorter filenames. If you installed Kladje with the Windows installer, you can update as usual from **Help → Check for Updates**. If you use the ZIP, close Kladje and extract the new archive.

## 0.8.1

Kladje now protects unsaved edits from accidental reloads. If the editor restarts, each window reopens its own document and offers to recover its draft right away.

### Other fixes

- Focus Mode and centered typing stay active when you switch documents. The sidebar remembers whether you last used Files or Outline.
- Word imports preserve prices, tildes and text such as `&copy;`. Bold text, links, numbered lists and code blocks handle more edge cases.
- A damaged list of recent documents no longer gets in the way of opening files. Running two copies of Kladje no longer causes one to overwrite the other’s settings or recent files.
- Kladje detects changes to files opened through symbolic links sooner. Replacing a file with identical content no longer triggers a conflict warning.
- Windows now blocks saves to files with multiple hard links, just as on Mac.
- Updated the HTML sanitizer, ammonia, to 4.2.7.

### License change

0.8.1 is the first release under the [Kladje Freeware License](https://github.com/cyberdeliaAI/kladje/blob/v0.8.1/LICENSE). It permits personal, educational and commercial use. The MIT license still covers 0.8.0 and all previously published MIT code.

## December 27, 2026 · Licensing change

Development has moved to a private repository. Kladje remains free. Versions after 0.8.0 are closed source. [Earlier MIT rights](README.md#license), the update feed and the issue tracker remain in place. No reinstall is needed.

## MIT releases

| Version | Date | Highlights |
| --- | --- | --- |
| [0.8.0](https://github.com/cyberdeliaAI/kladje/releases/tag/v0.8.0) | 2026-12-19 | Browse folders and search across notes. |
| [0.7.0](https://github.com/cyberdeliaAI/kladje/releases/tag/v0.7.0) | 2026-12-12 | Restore earlier versions with recovery protection. |
| [0.6.1](https://github.com/cyberdeliaAI/kladje/releases/tag/v0.6.1) | 2026-12-10 | Keep your place when a file reloads. |
| [0.6.0](https://github.com/cyberdeliaAI/kladje/releases/tag/v0.6.0) | 2026-12-03 | Hide preview buttons and run from a Windows ZIP. |
| [0.5.0](https://github.com/cyberdeliaAI/kladje/releases/tag/v0.5.0) | 2026-12-02 | Insert templates with Tab and edit tables visually. |
| [0.4.0](https://github.com/cyberdeliaAI/kladje/releases/tag/v0.4.0) | 2026-11-30 | Compare and restore earlier saves with Version History. |
| [0.3.0](https://github.com/cyberdeliaAI/kladje/releases/tag/v0.3.0) | 2026-11-29 | Format Markdown from the context menu. |
| [0.2.0](https://github.com/cyberdeliaAI/kladje/releases/tag/v0.2.0) | 2026-11-26 | Check for updates in the app. |
| [0.1.0](https://github.com/cyberdeliaAI/kladje/releases/tag/v0.1.0) | 2026-11-25 | First Mac and Windows preview. |
