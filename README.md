<h1><img src="docs/kladje-wordmark-panel.svg" alt="Kladje" width="240"></h1>

Kladje is a lightweight Markdown editor for macOS, with a Windows preview. Open a note, start writing, and see the finished page beside your text. Switch between Files and Outline to search a folder of notes or jump between sections of a long draft. Your documents stay in the folders you choose, as ordinary Markdown files you can open in any editor.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/outline-dark.png">
  <img src="docs/screenshots/writing-light.png" alt="A tide journal open in Kladje. The outline lists its sections, the editor shows the Markdown, and the preview shows the field notes with a tip and a checklist." width="100%">
</picture>

## Writing in Kladje

Drag a photo into a field note, tick an item off a checklist, or open yesterday’s notes in a second window while you write. Switch to the editor-only view when you want more room to write. When you’re ready to share it, export HTML or save a PDF through the Mac print dialog.

## Your files

Kladje works offline. Save with **⌘S** or turn on automatic saving. If another app changes a file while you have edits of your own, automatic saving pauses so you can compare the two versions. After an unexpected quit, Kladje can offer to restore a recent draft. In Finder, Quick Look shows a Markdown file the way Kladje renders it (macOS 13 or later).

## Updates

Once a day, Kladje asks GitHub whether a newer version exists. The request says nothing about your documents or settings. Turn the check off in **Settings → Updates**, or choose **Check for Updates…** in the Kladje menu (the Help menu on Windows) to check yourself. For the installed app, Kladje downloads the update and checks it against the checksum GitHub published. On macOS it also confirms Kladje’s Developer ID signature and Apple’s notarization. **Install and Restart** first asks about unsaved changes in every window.

The Windows ZIP edition shows **Download from GitHub** when an update is available. Close Kladje, extract the new ZIP and start `Kladje.exe` from the new folder.

## Availability

The preview targets Apple silicon and Intel Macs, and Windows PCs with an x64 processor. On Windows, choose the installer or extract the ZIP and open `Kladje.exe`. The ZIP requires Microsoft Edge WebView2. See [Releases](https://github.com/cyberdeliaAI/kladje/releases) for downloads.

On a Mac with [Homebrew](https://brew.sh/), install Kladje with:

```sh
brew install --cask cyberdeliaAI/apps/kladje
```

Kladje then keeps itself up to date through **Check for Updates…**, so `brew upgrade` leaves it alone.

Explore the [start screen](docs/screenshots/start.png) and [settings](docs/screenshots/settings.png), or read the [Markdown Guide](ui/guide.md) for tips and shortcuts.

Try the [Markdown compatibility test](tests/compatibility/) to see how tables, images and diagrams appear in the preview and in exports.

Kladje’s source code is available under the [MIT License](LICENSE). The Kladje name, icon and wordmark are reserved for Kladje.
