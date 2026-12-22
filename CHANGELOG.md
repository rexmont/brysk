# Changelog

Release notes for every Çanta version. The same notes are kept in
[`docs/releases/`](docs/releases/) and are used for the GitHub releases and the
Sparkle update feed.

## v0.2.2

- Fixed file drag and drop across apps: press and hold a file, press Cmd (Cmd+Tab) and drop it into another app. A native macOS drag session now starts on Cmd or window deactivation instead of waiting for a mouse move outside the window.
- Fixed Settings scrolling lag: the installed font list and DirectLook look settings are cached instead of rebuilt on every drawn frame.
- Fixed DirectLook's image thumbnail strip showing an empty placeholder under the current picture.
- Fixed previews getting stuck on an old DirectLook helper: a helper from a deleted or replaced app copy is now detected as stale even when its binary path no longer exists.
- Moved the interface font settings to the DirectLook section of Settings and removed the duplicate DirectLook text font controls.

## v0.2.1

- Added Aero theme option in Appearance and made it the default.
- Restored transfer/copy dialog as default progress view.
- Fixed dashboard removable-device context menu (Eject) on macOS volumes under `/Volumes`.
- Added plain-text file paths to clipboard when copying files (paste paths in text editors).
- Updated About page (brysk upstream link, pishguy.ir, ntfs in third-party libraries).
- Updated README screenshots.

## v0.2.0

First release under the Çanta name.

- Aero glass interface: configurable accent and command-bar gradient colours, glass strength, blur, window opacity, text colour and font.
- Copy/move transfer dialog with progress, live speed chart, per-item and pause-all controls; cancel asks whether to keep or undo partial items.
- NTFS read/write mounting with the ntfsmac runtime embedded in the app (no separate installation), auto-mount, sidebar status and a context-menu mount action.
- Dual-sidebar split panes, network server discovery (Bonjour + LAN scan), volume progress bars, hierarchical Desktop tree in the menu-bar icon.
- Terminal panel: resizable height, configurable font family/size, text selection, Cmd+C/Cmd+V, blinking filled cursor and shell line-editing keys.
- Enter opens folders and launches files; Cmd+Left / Cmd+Right navigate back/forward.
- In-app updates via Sparkle from GitHub Releases (pishguy/chanta).

## v0.1.2

- Pin the user's home directory below Applications.
- Show online volumes mounted by third-party apps.

## v0.1.1

Minor fixes.

## v0.1.0

- Native macOS menus, Command shortcuts, dialogs, sharing and permission onboarding.
- Tabs, split panes, multiple views, Finder-style file operations and drag previews.
- DirectLook previews for images, video, PDFs, text and archives, with sharper image loading.
- Fast name search, asynchronous listing and thumbnails, and memory/performance improvements.
- Optional Finder Dock-click replacement that works after Quit through a small background helper.
- Signed in-app updates, HyperSearch, and an optional menu-bar icon (off by default).

## v0.1.0-alpha.1

Initial alpha release of Çanta.
