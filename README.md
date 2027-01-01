<p align="center">
  <a href="https://kladje.app/"><picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/header-dark.png">
    <img src="docs/header-light.png" width="100%" alt="Kladje. A calm Markdown editor. Write in plain text and see the finished page beside it. Free for Mac and Windows.">
  </picture></a>
</p>

<p align="center">
  <b><a href="https://github.com/cyberdeliaAI/kladje/releases/latest">Download Kladje</a></b> &nbsp;·&nbsp;
  <a href="https://kladje.app/">kladje.app</a> &nbsp;·&nbsp;
  <a href="https://kladje.app/help/">Help</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">What’s new</a> &nbsp;·&nbsp;
  <a href="https://github.com/cyberdeliaAI/kladje/discussions">Discussions</a> &nbsp;·&nbsp;
  <a href="#license">License</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/journal-dark.webp">
  <img src="docs/screenshots/journal-light.webp" alt="A tide journal in Kladje with the outline, Markdown text and finished page side by side." width="100%">
</picture>

*From left to right — the outline, your Markdown and the finished page.*

## A note by the water

Type `## At the footbridge` and the heading appears in the outline and on the page. Tick an item in the preview and Kladje checks it off in the Markdown too.

Where did you see the redshank? **Find in Folder** searches the notes you saved. Choose a match to jump to the line. Your notes stay in the folders you choose as ordinary Markdown files.

## Download and install

Choose a file under **Assets** on the [latest release](https://github.com/cyberdeliaAI/kladje/releases/latest). GitHub’s automatic source archives for new versions contain this public documentation.

| Computer | Download | How to install |
| --- | --- | --- |
| Mac with Apple silicon or Intel | `Kladje_…_universal.dmg` | Open the signed and notarized disk image and drag Kladje to Applications. |
| Windows x64 | `Kladje_…_windows-x64-setup.exe` | Run the installer for your user account. |
| Windows x64 without installation | `Kladje_…_windows-x64.zip` | Extract all files and open `Kladje.exe`. Requires Microsoft Edge WebView2. |

The Windows downloads are unsigned. Windows may show a SmartScreen warning. Check the [installation guide](https://kladje.app/help/install/) for requirements and the release’s `SHA256SUMS.txt` for checksums.

On a Mac with [Homebrew](https://brew.sh/), you can also run

```sh
brew install --cask cyberdeliaAI/apps/kladje
```

## Updates

**Keep your existing installation.** Since 0.2.0, Kladje checks this public release feed once a day by default. Choose **Check for Updates…** in the Kladje menu on Mac or Help on Windows. Kladje checks the download against GitHub’s SHA-256 digest. On Mac, Kladje also checks its Developer ID and Apple notarization before replacing the app. Homebrew installations use this same updater.

The first preview (0.1.0) predates the updater and needs a manual download. The Windows ZIP edition also updates manually. Close Kladje and extract the new ZIP. Your notes stay where you saved them.

## Using Kladje

Choose **View → Document Outline** to keep headings on the left, even in a narrow window. Use the pin beside the close button to switch between the sidebar and a floating panel. Kladje remembers the choice for Files and Outline.

Open the [Markdown guide](docs/markdown-guide.md), explore the [start screen](docs/screenshots/start.png) and [settings](docs/screenshots/settings.png), or visit [kladje.app](https://kladje.app/).

## Community

[Discussions](https://github.com/cyberdeliaAI/kladje/discussions) · [Report a bug](https://github.com/cyberdeliaAI/kladje/issues) · [Sponsor](https://github.com/sponsors/cyberdeliaAI)

[What are you writing in Kladje?](https://github.com/cyberdeliaAI/kladje/discussions/63) Share a tip or ask a question about Markdown, the preview or working with folders.

For bug reports, include your Kladje version, operating system and steps to reproduce the problem. Leave private documents and personal information out of public reports.

## License

Kladje stays free, including for work. **Versions after 0.8.0 are closed source** under the [Kladje Freeware License](LICENSE). Development now takes place privately. Downloads, release notes, guides and feedback remain here.

[Version 0.8.0](https://github.com/cyberdeliaAI/kladje/tree/v0.8.0), earlier MIT releases and [the last public development snapshot](https://github.com/cyberdeliaAI/kladje/tree/ed6a5fc3d0f668955d42254376b6de72bc6bc5b9) retain the [original MIT license](licenses/Kladje-MIT.txt). Existing contributions and third-party components keep their own terms. See the licenses included with your download.
