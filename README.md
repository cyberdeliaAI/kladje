<h1><img src="docs/kladje-wordmark-panel.svg" alt="Kladje" width="240"></h1>

**[Download Kladje](https://github.com/cyberdeliaAI/kladje/releases/latest)** · [What’s new](CHANGELOG.md) · [Help](https://kladje.app/help/) · [Report a problem or suggest a feature](https://github.com/cyberdeliaAI/kladje/issues)

Kladje is a free Markdown editor for Mac and Windows. Write on the left and see the finished page on the right. Browse a folder of notes or jump to a heading in a long draft. Your documents stay in the folders you choose as ordinary Markdown files.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/outline-dark.png">
  <img src="docs/screenshots/writing-light.png" alt="A tide journal in Kladje with the outline, Markdown text and finished page side by side." width="100%">
</picture>

## Download and install

Choose a file under **Assets** on the [latest release](https://github.com/cyberdeliaAI/kladje/releases/latest). GitHub’s automatic source archives for new versions contain this public documentation.

| Computer | Download | How to install |
| --- | --- | --- |
| Mac with Apple silicon or Intel | `Kladje_…_universal.dmg` | Open the signed and notarized disk image and drag Kladje to Applications. |
| Windows x64 | `Kladje_…_windows-x64-preview-setup.exe` | Run the installer for your user account. |
| Windows x64 without installation | `Kladje_…_windows-x64-preview.zip` | Extract all files and open `Kladje.exe`. Requires Microsoft Edge WebView2. |

Windows previews are unsigned. Windows may show a SmartScreen warning. Check the [installation guide](https://kladje.app/help/install/) for requirements and the release’s `SHA256SUMS.txt` for checksums.

On a Mac with [Homebrew](https://brew.sh/), you can also run

```sh
brew install --cask cyberdeliaAI/apps/kladje
```

## Updates

**Keep your existing installation.** Kladje checks this same public release feed once a day by default. Choose **Check for Updates…** in the Kladje menu on Mac or Help on Windows. Kladje checks the download against GitHub’s SHA-256 digest. On Mac, Kladje also checks its Developer ID and Apple notarization before replacing the app. Homebrew installations use this same updater.

The Windows ZIP edition still updates manually. Close Kladje and extract the new ZIP. Your notes stay where you saved them.

## Using Kladje

Open the [Markdown guide](docs/markdown-guide.md), explore the [start screen](docs/screenshots/start.png) and [settings](docs/screenshots/settings.png), or visit [kladje.app](https://kladje.app/). For help with a problem, include your Kladje version, operating system and steps to reproduce it in an [issue](https://github.com/cyberdeliaAI/kladje/issues). Leave private documents and personal information out of public reports.

## License

Kladje stays free, including for work. **Versions after 0.8.0 are closed source** under the [Kladje Freeware License](LICENSE). Development now takes place privately. Downloads, release notes, guides and feedback remain here.

[Version 0.8.0](https://github.com/cyberdeliaAI/kladje/tree/v0.8.0), earlier MIT releases and [the last public development snapshot](https://github.com/cyberdeliaAI/kladje/tree/ed6a5fc3d0f668955d42254376b6de72bc6bc5b9) retain the [original MIT license](licenses/Kladje-MIT.txt). Existing contributions and third-party components keep their own terms. See the licenses included with your download.
