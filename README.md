<p align="center">
  <img src="packaging/macos/Chanta.icon/Assets/Artwork.png" alt="Çanta — a fast macOS file manager built with Rust" width="128">
</p>

<h1 align="center">Çanta</h1>

<p align="center">
  A fast, native macOS file manager written in Rust — with an Aero-glass interface,
  dual panes, embedded NTFS read/write, a built-in terminal and in-app updates.
</p>

<p align="center">
  <a href="LICENSE">MIT License</a> · macOS 13+ · Apple silicon &amp; Intel
</p>

> **Name:** the app is called **Çanta** (Turkish for *bag*). In paths, binaries and
> package identifiers it is written in ASCII as **`chanta`**.

Çanta is an enhanced fork of [Brysk](https://github.com/rexmont/brysk), which is itself a
macOS rework of [rustyfiles](https://github.com/gelenmedya/rustyfiles) by Özer Güzel.
Çanta is **inspired by and built on Brysk** — it keeps the shared Rust core, native macOS
layer and preview pipeline, and extends them with the features below. It is not affiliated
with or endorsed by the upstream authors.

## Features

### Interface and navigation

- **Aero glass interface** — optional Windows 7–style glass frame with orbs, a
  customizable command bar gradient (edge and middle colours), glass strength, blur,
  window opacity, text colour and app accent, all editable in Settings.
- **Tabs and split panes** — split a tab into two panes, each with its own sidebar; open
  the other pane on any folder, duplicate tabs, or open a folder in a new tab.
- **Views** — details (with sortable columns and grouping), grid, columns, cards and
  list; saved shelf, preview pane and per-folder zoom.
- **Keyboard-first** — `Enter` opens a folder or launches a file, `Cmd+Left` / `Cmd+Right`
  go back and forward, `Cmd+[` / `Cmd+]` also navigate, plus macOS Command shortcuts and
  Explorer-style keys side by side. Rename with `F2`.
- **Session restore, tabs, history** and a command palette.

### Files and power tools

- **Own copy/move engine** — queue, verification, speed limit, Finder-style
  `name copy` clashes (nothing is overwritten) and a Windows 7–inspired transfer dialog
  with progress, live speed chart, per-item and pause-all controls. Cancelling asks
  whether to keep partial items or undo them.
- **NTFS read/write** — the ntfsmac runtime is bundled inside the app, so NTFS volumes
  are auto-mounted for writing with no separate installation. Right-click an NTFS
  volume and choose **“NTFS: mount for writing”**; a mounting indicator appears in the
  sidebar while it connects (administrator approval is requested by macOS).
- **Volume and disk usage** — 3D volume progress bars in the sidebar and Dashboard that
  turn red above 90%, on-demand folder sizes and a disk-usage analyser.
- **Network** — Bonjour discovery plus a LAN scan finds file servers (SMB/AFP/NFS);
  connect to a server directly and browse mounted shares.
- **Archives as folders** — open ZIP, 7z, tar and more like a directory, copy items out,
  or extract in the background.
- **Trash with its own journal and undo**, Finder tags, Git status column, bulk rename
  with patterns, regex and find/replace.
- **Quick Look–style preview** — press `Space` to preview images, video with sound, PDFs,
  text/code, archives and more in a separate high-performance viewer.

### Terminal

- **Built-in terminal panel** (`Ctrl+\``) — a real PTY shell under the file list with a
  resizable height (drag its top edge), selectable text, `Cmd+C` / `Cmd+V` clipboard
  support, a filled blinking cursor and shell line-editing keys (`Option+Backspace`,
  `Cmd+Backspace`, `Cmd+←/→`, `Cmd+K`). Font family and size are configurable in Settings.

### macOS integration

- **Native menu bar**, Dock/background behaviour and Share sheet.
- **Finder Dock-click helper (optional)** — opens Çanta when Finder's Dock icon is
  clicked, including after Quit; toggle it in Settings.
- **Menu-bar tray icon** — with a hierarchical Desktop folder tree (double-click opens a
  folder in Çanta).
- **DirectLook** — fast native previews and a gallery viewer.
- **49 interface languages** (English, Turkish, Persian and more).

### Updates

- **Auto-update via Sparkle** — installed release builds check the GitHub Releases feed
  at `pishguy/chanta`, show an update badge when a newer build is available and download
  and install it in-app. A manual **Check for Updates…** button is in Settings → About.

## Install

Download the latest release from
[github.com/pishguy/chanta/releases](https://github.com/pishguy/chanta/releases), open the
DMG and drag **Çanta** into Applications.

Updates after that are handled by the built-in updater (Sparkle).

## Build from source

Requires macOS 13+, Xcode command-line tools and Rust (stable):

```sh
git clone https://github.com/pishguy/chanta.git
cd chanta
./scripts/build-macos.sh            # → target/Chanta Debug.app
open "target/Chanta Debug.app"
```

Release build:

```sh
PROFILE=release ./scripts/build-macos.sh   # → target/release/Chanta.app
```

Debug builds use their own bundle identifier, settings folder and DirectLook instance, so
they do not touch the installed release app.

To re-vendor the bundled NTFS runtime after an ntfsmac update:

```sh
./scripts/vendor-ntfsmac.sh
```

## Keyboard shortcuts (highlights)

| Action | Shortcut |
| --- | --- |
| Open folder / launch file | `Enter` |
| Back / Forward | `Cmd+←` / `Cmd+→`, or `Cmd+[` / `Cmd+]` |
| Up | `Cmd+↑` or `Alt+↑` |
| New tab / close tab | `Cmd+T` / `Cmd+W` |
| Split dual pane | `Ctrl+Shift+D` |
| Terminal panel | `Ctrl+\`` |
| Preview | `Space` |
| Rename | `F2` |
| Refresh | `Cmd+R` |
| Settings | `Cmd+,` |

## Credits

- [Brysk](https://github.com/rexmont/brysk) — the macOS fork whose work Çanta is inspired by
  and built upon.
- [rustyfiles](https://github.com/gelenmedya/rustyfiles) by Özer Güzel — the original
  project Çanta ultimately derives from.
- [Sparkle](https://github.com/sparkle-project/Sparkle) — macOS update framework.
- [ntfsmac](https://github.com/khr898/ntfsmac) by Kaveen — embedded NTFS read/write runtime.
- [finder-replace](https://github.com/mishamyrt/finder-replace) by Mikhail Khrustik — basis
  of the Finder Dock-click integration.

All third-party notices are collected in [NOTICE](NOTICE) and the full MIT licence is in
[LICENSE](LICENSE); both ship inside every `Chanta.app` bundle.
