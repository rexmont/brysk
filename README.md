# Çanta

<p align="center">
  <img src="docs/readme/glossy-neon-glass-ui-panel.webp" alt="Çanta banner" width="100%" />
</p>

<p align="center">
  <strong>A fast, native macOS file manager built in Rust.</strong><br/>
  Browse, copy, move, archive, preview, and manage files with a lightweight desktop-first workflow.
</p>

<p align="center">
  <a href="https://github.com/pishguy/chanta/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/pishguy/chanta?display_name=tag&sort=semver" /></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg" /></a>
  <img alt="Platform: macOS" src="https://img.shields.io/badge/platform-macOS-black" />
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-orange" />
</p>

Çanta (ASCII: `chanta`) is an enhanced macOS fork inspired by the work from [rexmont/brysk](https://github.com/rexmont/brysk), which itself is based on rustyfiles by Özer Güzel. The project keeps the fast, keyboard-friendly file-manager direction while evolving into its own app identity, release pipeline, and macOS-focused improvements.

---

## Screenshots

<p align="center">
  <img src="docs/screenshots/screen-1.png" alt="Çanta screenshot 1" width="100%" />
</p>

<p align="center">
  <img src="docs/screenshots/screen-2.png" alt="Çanta screenshot 2" width="49%" />
  <img src="docs/screenshots/screen-3.png" alt="Çanta screenshot 3" width="49%" />
</p>

<p align="center">
  <img src="docs/screenshots/screen-4.png" alt="Çanta screenshot 4" width="49%" />
  <img src="docs/screenshots/screen-5.png" alt="Çanta screenshot 5" width="49%" />
</p>

<p align="center">
  <img src="docs/screenshots/screen-6.png" alt="Çanta screenshot 6" width="49%" />
  <img src="docs/screenshots/screen-8.png" alt="Çanta screenshot 8" width="49%" />
</p>

## What Çanta focuses on

- **Native macOS feel**: desktop app bundle, Finder integration helpers, Quick Look / macOS-oriented workflows.
- **Speed-first file operations**: real copy/move/delete engine paths with progress tracking and cancellation support.
- **Archive workflows**: browse and extract supported archives inside the app.
- **Practical UI details**: keyboard navigation, tabs/panes workflow, context actions, and focused dialogs.
- **Safety-minded extraction**: archive extraction limits for path traversal / zip-slip style escapes and oversized payloads.
- **Measurable performance**: benchmark harness and saved reports for listing/copy/move/delete/search/archive.

---

## Key features

### File management
- List, navigate, open, copy, move, rename, and delete files/folders.
- Keyboard-friendly navigation (including Enter to open, Cmd+Left/Right history navigation).
- Drag and drop within the app, to Finder and to other apps — including holding a file, pressing Cmd+Tab and dropping it into the app you switched to.
- Context menu actions for common file operations.
- Dedicated transfer dialog for copy/move operations with progress details.

<p align="center">
  <img src="docs/screenshots/screen-2.png" alt="Çanta file management" width="100%" />
</p>

### Panes, sidebar & navigation
- Multi-pane/tab workflow with a dedicated sidebar.
- Improved command bar for quick navigation and actions.
- Internal network visibility and browsing for local network locations.

### Archive support
- Open supported archives directly in Çanta and browse their contents.
- Extract archives with safety limits (entry count, total size, file size, nesting/path checks).
- Create archive dialog adapts options to selected format (e.g. 7z-specific dictionary options).

### Built-in tools / UX
- Search and filtering tools.
- Preview/inspection workflows, including DirectLook for images, video, PDFs, text and archives with a thumbnail strip.
- Dark and light UI appearance.
- Manual appearance settings for customizing the app look (theme/colors/UI style).

<p align="center">
  <img src="docs/screenshots/screen-3.png" alt="Çanta UI" width="100%" />
</p>

### Updates (macOS)
- Sparkle-based update flow for macOS releases.
- Appcast/feed and signed release artifacts for update delivery.

---

## Changelog

See [CHANGELOG.md](CHANGELOG.md) for release notes and highlights from every version.

---

## Install (macOS)

### Option 1: Download release
1. Download the latest DMG from [Releases](https://github.com/pishguy/chanta/releases/latest).
2. Open the DMG and move **Chanta.app** to `/Applications`.
3. Launch Çanta from Applications.

> Note: depending on signing/notarization state of a build, macOS Gatekeeper may require confirming the first launch.

### Option 2: Build locally
```bash
git clone https://github.com/pishguy/chanta.git
cd chanta
PROFILE=release ./scripts/build-macos.sh
open "target/release/Chanta.app"
```

To install the locally built app:
```bash
ditto "target/release/Chanta.app" "/Applications/Chanta.app"
```

---

## Build & packaging

### Development/debug build
```bash
./scripts/build-macos.sh
```

### Release build
```bash
PROFILE=release ./scripts/build-macos.sh
```

### Package DMG (signed/notarized workflow)
```bash
CHANTA_DEVELOPER_ID='Developer ID Application: ...' \
CHANTA_NOTARY_PROFILE='your-notary-profile' \
./scripts/package-macos.sh
```

The packaging scripts also handle Sparkle framework preparation/signing and appcast generation.

---

## Performance & benchmarks

Çanta includes a benchmark harness (`rf-bench`) for reproducible local measurements.

Example:
```bash
cargo run -p rf-bench --release -- --out docs/benchmarks --phase3
```

Reports are stored under `docs/benchmarks/` (JSON/Markdown), including:
- listing performance
- real copy/move/delete engine measurements
- search/archive timings
- environment metadata

This helps validate changes with evidence instead of assumptions.

---

## Security notes (archive extraction)

Archive extraction is hardened with policy/limit checks in `rf-archive` (path safety and extraction resource limits). The goal is to reduce risk from malicious archives (e.g. traversal/zip-slip patterns and oversized extraction payloads) while keeping normal archive workflows usable.

---

## Project structure (high level)

- `crates/rf-app/` — main app/UI
- `crates/rf-mac/` — macOS-specific integration (file ops, Finder/Quick Look helpers, etc.)
- `crates/rf-archive/` — archive listing/extraction/creation
- `crates/rf-bench/` — benchmark harness
- `packaging/macos/` — macOS packaging assets (plist, icons, entitlements, appcast)
- `scripts/` — build/package/release helper scripts
- `docs/` — docs, release notes, benchmarks

---

## Development

### Run tests (examples)
```bash
cargo test -p rf-mac --lib
cargo test -p rf-archive
```

### Useful scripts
- `scripts/build-macos.sh` — build app bundle
- `scripts/package-macos.sh` — DMG packaging/signing/notarization flow
- `scripts/make-macos-appcast.py` — appcast generation

---

## Credits / upstream

Çanta is an enhanced fork inspired by [rexmont/brysk](https://github.com/rexmont/brysk), which is itself based on rustyfiles by Özer Güzel.

- Upstream project: https://github.com/rexmont/brysk
- rustyfiles lineage (as credited upstream): Özer Güzel

Thanks to the upstream authors and contributors whose work made this project possible.

---

## License

MIT — see [LICENSE](LICENSE) and [NOTICE](NOTICE).
