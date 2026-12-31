<h1 align="center">Atonacht</h1>

<p align="center">
  <b>Notes that live on your computer.</b><br>
  A native notes app built with Rust + GPUI: real folders, Markdown that formats itself, and a whiteboard inside your notes. Free and open source.
</p>

<p align="center">
  <b>Inside RustyFiles</b>: Atonacht is packaged as an add-on, so it follows RustyFiles' theme, colours, accent, font, text size and window material (HyperGlass included) from <code>look.json</code>. <a href="docs/ADDONS.md">About the add-on →</a>
</p>

<p align="center">
  <a href="https://github.com/pham-noah/atonacht-revival/releases/latest"><img src="https://img.shields.io/github/v/release/pham-noah/atonacht-revival?label=release&color=2f6feb" alt="Latest release"></a>
  <a href="https://github.com/pham-noah/atonacht-revival/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/pham-noah/atonacht-revival/ci.yml?branch=main&event=schedule&label=CI" alt="CI status"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Android%20%7C%20macOS%20%7C%20Linux-lightgrey" alt="Windows, Android, macOS and Linux">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20GPUI-dea584?logo=rust" alt="Built with Rust and GPUI">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/pham-noah/atonacht-revival?color=green" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/status-beta-orange" alt="Beta">
  <a href="https://discord.gg/tz42eZyNtD"><img src="https://img.shields.io/badge/Discord-join-5865F2?logo=discord&logoColor=white" alt="Discord"></a>
  <a href="https://rustyard.store/apps/atonacht/"><img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard"></a>
</p>

<p align="center">
  <a href="https://github.com/pham-noah/atonacht-revival/releases/download/v0.1.5/atonacht-0.1.5-windows-x64-setup.exe"><b>Download for Windows</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/pham-noah/atonacht-revival/releases/download/v0.1.5/atonacht-0.1.5-android-arm64.apk"><b>Download for Android</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/pham-noah/atonacht-revival/releases"><b>Releases</b></a>
</p>

<p align="center">
  <a href="#download"><b>Download</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#performance">Performance</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

> [!NOTE]
> Atonacht is in **beta** and changing quickly. If you hit a bug or have an idea, please [open an issue](https://github.com/pham-noah/atonacht-revival/issues).

## Why Atonacht

**📁 Your notes are just files.** No account, no cloud. Every folder in the sidebar is a real folder on your disk, and every note is a file named after its title: `.md` for Markdown, `.xml` for older rich documents, `.excalidraw` for boards. Sync them with iCloud, Git or anything you like. If you ever stop using Atonacht, your files stay right where they are.

**🔒 What goes over the network.** Only what you turn on or ask for: web images shown in notes (Settings › Network & Privacy turns that off), fonts downloaded when a whiteboard needs its Chinese, Japanese or Korean handwriting or you pick a document font, GitHub sync once you set it up, and the update check. Crash records stay on your computer. Started as a RustyFiles add-on, Atonacht does not check for updates itself.

**⚡ Native, and fast.** The whole interface is drawn on the GPU by Rust and [GPUI](https://www.gpui.rs/). No Electron, no WebView. In a one-million-character note, typing takes about 5 ms a frame, and a 120 Hz display allows 8.3.

**✍️ Write and draw in one place.** Type `#`, `-`, `[]` or `>` and Markdown formats itself. When words are not enough, put a whiteboard right in the note. Pasting from Feishu (Lark) or a web page keeps its structure.

## Features

### Write

Headings, lists, to-dos, quotes, callouts, columns, tables with merged cells, code with syntax highlighting, LaTeX math, images, files and covers. Markdown shortcuts work as you type, and the `/` menu has everything else. Mention another note to link it; the other note lists its backlinks. Databases keep records with select, date, number, formula, lookup and link fields, in views you filter, sort and group; each cell of a Notes column is a real note. The … menu has Focus Mode and Typewriter Mode, ⌘⇧F turns on Paragraph Focus, and View › Zoom In enlarges the text alone.

### Draw

Boards are a whiteboard ported from Excalidraw: shapes, arrows that stay attached, freehand, text, sticky notes, frames and pictures. Put one inside a note, or keep it as an `.excalidraw` file that excalidraw.com opens. Zoom with a trackpad pinch; a board with 10,000 shapes stays smooth.

### Organize in real folders

The sidebar groups your top-level folders. Open one and its page shows subfolders as stacks of their pages, and the list view sorts by any column. Add any folder on your computer with **Add Folder** and it is used where it is. Hold a note over a folder and it opens for you; folders go inside folders, pages and folders move between top-level folders, and every move can be undone. Pin notes to the top of the sidebar, search every title and line from the search icon or `⌘ J`, and find and replace within a note, with regular expressions if you like. Deleted notes wait in the Trash for as many days as you choose. A Markdown file opened on its own is edited in its own window, right where it is.

### Bring your notes

Drag Markdown files and folders onto a folder's page or straight into a sidebar folder. A note exports as Markdown or PDF, or goes straight to the printer. A whole folder exports as a `.zip` with its pictures under `assets/`.

### Work with agents

The `atonacht-cli` command line tool lets an AI agent (Claude Code, Codex and others) read, search and edit the same library you write in. It finds blocks by outline, edits through the same engine as the app, rewrites links when notes move, adds rows to databases and draws on boards, and refuses to overwrite what you changed since it read. A note you have open takes in the agent's edit as it lands, every save keeps the previous text as a version, and `atonacht-cli run` takes a whole JavaScript script as one change that is written in full or not at all. Settings › Agent gives your agent one line to paste and, on macOS, installs the command. The [Atonacht agent skill](#use-with-ai-agents) teaches Claude Code, Codex and other agents to reach for `atonacht-cli` whenever you ask about your notes.

`atonacht-cli` ships inside the app. On macOS, put it on your PATH with `ln -s /Applications/Atonacht.app/Contents/MacOS/atonacht-cli /usr/local/bin/atonacht-cli`; on Windows the installer adds it to PATH. See [docs/design/CLI.md](docs/design/CLI.md).

### And more

- **Version history**: every note keeps snapshots as it saves (20 by default, up to 30). Open one to see what changed in place, restore it in one click, or give it a name.
- **Quick notes**: on macOS, a global shortcut (`⌥ Space` by default) opens a small note window over any app.
- **Your look**: four built-in styles: Craft, Feishu, Notion and Obsidian, each with a dark look worked out from its colours, or your own CSS ([docs/THEMES.md](docs/THEMES.md)). Choose the interface and document fonts, and the interface language (English, 한국어, العربية, Español, Français, 日本語, Türkçe, Tiếng Việt, 繁體中文, Русский, or follow the system).
- **Your keys**: press `⌘ /` to see every shortcut, and rebind or clear any of them. On Windows and Linux, Ctrl stands in for ⌘ and Alt for ⌥.
- **Housekeeping**: each folder's ⋯ in Settings › Sync finds images and files no note uses any more and moves them out once you confirm.
- **Updates**: new versions install from inside the app after their signature is verified. Automatic checks can be turned off.
- **Inside RustyFiles**: installed as an add-on, Atonacht follows RustyFiles' `look.json` while it runs and leaves updates and removal to RustyFiles ([docs/ADDONS.md](docs/ADDONS.md)).

## Download

| Platform | Package | Requirements |
|---|---|---|
| **Windows** (x64) | [atonacht-0.1.5-windows-x64-setup.exe](https://github.com/pham-noah/atonacht-revival/releases/download/v0.1.5/atonacht-0.1.5-windows-x64-setup.exe) | Windows 10 version 1809 or later |
| **Android** (arm64) | [atonacht-0.1.5-android-arm64.apk](https://github.com/pham-noah/atonacht-revival/releases/download/v0.1.5/atonacht-0.1.5-android-arm64.apk) | Android 10 (API 29) or later; sideload |
| **RustyFiles add-on** | [atonacht-0.1.8-x64.zip](https://github.com/pham-noah/atonacht-revival/releases/download/v0.1.8/atonacht-0.1.8-x64.zip) | Install from RustyFiles' add-on list |

- **Windows**: run the installer. By default it installs for the current user only, and uninstalling never deletes your notes. If SmartScreen appears on first launch, click **More info → Run anyway**.
- **Android**: copy the APK to the device and open it; Android asks you to allow installs from this source.
- **RustyFiles**: open Settings › Add-ons in RustyFiles and install Atonacht from the list, or point a test copy at its own list with `RUSTYFILES_ADDONS_MANIFEST`. RustyFiles unpacks `atonacht.exe` into its add-ons folder and starts it with `--theme` and `--lang`; Atonacht reads `look.json` from there and follows it live ([docs/ADDONS.md](docs/ADDONS.md)).
- **macOS and Linux**: the packages are built and validated by CI, but this fork's releases ship only the Windows installer, the Android APK and the add-on zip.

Every release and its SHA-256 checksums are on [GitHub Releases](https://github.com/pham-noah/atonacht-revival/releases).

On first launch, Atonacht opens straight into an **Atonacht** folder in your Documents with a **Getting started** guide: a ten-minute tour of the main features. Existing notes are never overwritten. Add other folders, or drag Markdown files onto one, whenever you like.

## Use with AI agents

> **Requires the latest Atonacht release.** The Agent settings page and the `atonacht-cli` commands the skill relies on. If `atonacht-cli` isn't found, a command is unknown, or Settings has no Agent, update to the latest Atonacht from [GitHub Releases](https://github.com/pham-noah/atonacht-revival/releases).

Two pieces: the `atonacht-cli` command line tool, which ships inside the Atonacht app, and the agent skill in [`skills/atonacht`](skills/atonacht/SKILL.md), which teaches the agent to use it.

1. **Install the skill** with the [skills](https://github.com/vercel-labs/skills) CLI (needs Node.js):

   ```sh
   npx skills add pham-noah/atonacht-revival -g -y -a claude-code   # or -a codex, …; leave out -a to choose
   ```

2. **Put `atonacht-cli` on your PATH.** macOS: Settings › Agent › Install Command in Atonacht (it links `atonacht-cli` into `~/.local/bin`), or `ln -sf /Applications/Atonacht.app/Contents/MacOS/atonacht-cli ~/.local/bin/atonacht-cli`. Windows: the installer adds it to your PATH (open a new terminal).

3. **Check:** `atonacht-cli ls` lists the folders Atonacht has open.

An agent can do all of this for you. Tell it: *Install the Atonacht skill and CLI by following https://github.com/pham-noah/atonacht-revival/blob/main/docs/AGENT_INSTALL.md*. That page gives each agent (Claude Code, Codex, others) the exact commands.

## Sync with GitHub

Each top-level folder can sync to a GitHub repository of yours, without git on the computer. Open Settings › Sync, choose the folder, sign in with GitHub or paste a token with Contents read and write, and pick the repository and branch. Sync now uploads and takes changes; Sync by itself, off by default, syncs a few seconds after you stop editing. A conflict is shown before you choose which side wins. The token is kept outside the library, in `%APPDATA%\Atonacht\sync-token` on Windows, so it never travels with your notes.

There is no hosted Atonacht account or cloud sync in this fork.

## Performance

Frame processing time over 100 consecutive operations in a mixed document of **1 million characters** and 549 chapters:

| Operation | P50 | P95 |
|---|---:|---:|
| ⌨️ Typing | **5.06 ms** | 5.78 ms |
| ⌫ Backspace | **4.99 ms** | 5.55 ms |
| 🖱️ Scrolling | **2.08 ms** | 4.14 ms |

A 120 Hz display gives each frame 8.3 ms. Even at P95 on a million-character document, there is headroom left.

| | |
|---|---|
| macOS download | ~18 MB |
| Windows installer | ~14 MB |
| Runtime | No WebView, no Electron, no background services |

<sub>Apple M5 Pro / 48 GiB, macOS 26.5, release build; measured upstream before the fork. Methodology and scripts to reproduce: [docs/PERFORMANCE.md](docs/PERFORMANCE.md).</sub>

## Contributors

Thanks to everyone who has helped build Atonacht. Issues and pull requests are welcome. Building, testing and code conventions are in [CONTRIBUTING.md](CONTRIBUTING.md).

See the [contributor graph](https://github.com/pham-noah/atonacht-revival/graphs/contributors).

## Recent updates

- **0.1.8** (Dec 28): a new app icon; the interface now speaks nine languages (English, 한국어, العربية, Español, Français, 日本語, Türkçe, Tiếng Việt, 繁體中文) picked in Settings › General › Basics or from the system; dependency bumps and the build checks fixed across platforms.
- **0.1.7** (Dec 27): page transitions in RustyFiles' WinUI style (Appearance › Page transitions); a quieter sidebar with Calendar and Board inside Tasks as tabs; the Tasks list, calendar and board tidied; daily notes start with an italic date line and a checkbox prompt.
- **0.1.6** (Dec 25): RustyFiles add-on: starts from RustyFiles' add-on list and follows its `look.json`, theme, colours, accent, font, text size and window material (HyperGlass and its `glass.surface` wash included). RustyFiles updates it, and `--uninstall` clears the Start with Windows entry.
- **0.1.5** (Dec 19): upstream 0.2.13 merged; a library can be locked read-only; a folder exports as a `.zip`; the CLI gains window control; hosted cloud sync, accounts, usage stats, crash sending, the iOS and Web builds and the one-time importers are gone, and the interface is English only.
- **0.1.4** (Dec 16): upstream 0.2.12 merged; build and CI fixes; sign in to GitHub for sync instead of pasting a token.
- **0.1.3** (Dec 13): GitHub sign-in for sync; the CLI is `atonacht-cli`; block editing shortcuts; fixes.
- **0.1.2** (Dec 13): the in-app updater signs with this fork's own key and reads signed manifests; downloadable fonts come from this repo's releases.
- **0.1.1** (Dec 13): rebrand fixes: `atonacht-cli` everywhere, telemetry removed from both binaries, the default library is `Documents\Atonacht`.
- **0.1.0** (Dec 13): first public release of the revival: Atonacht on Windows and Android.

Full notes for each version are on [Releases](https://github.com/pham-noah/atonacht-revival/releases).

## License

The code is licensed under [MIT](LICENSE). Third-party code, fonts and assets are listed in [THIRD_PARTY.md](THIRD_PARTY.md).

Some assets are not covered by the MIT license:

- The Nucleo icons in `assets/icons/` (82) and `assets/editor-icons/` (24) are under a commercial Nucleo license. Do not extract or redistribute them on their own.
- The name "Atonacht" and this app's icon belong to this fork (`tools/branding/` draws the icon); replace them in forks.

## Star History

<a href="https://www.star-history.com/#pham-noah/atonacht-revival&type=date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=pham-noah/atonacht-revival&type=date&theme=dark" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=pham-noah/atonacht-revival&type=date" />
  </picture>
</a>
