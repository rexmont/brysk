# Working with upstream

This repository is a fork of [gelenmedya/rustyfiles](https://github.com/gelenmedya/rustyfiles).
Brysk is a macOS file manager built on the same shared Rust crates (`rf-core`, `rf-app`, …), with
its own GPUI interface and its own native macOS layer. On macOS `rf-win` is a façade that
re-exports `rf-mac`.

## Remotes

| Remote | URL | What it is |
| --- | --- | --- |
| `origin` | `https://github.com/rexmont/brysk` | this fork (push here) |
| `upstream` | `https://github.com/gelenmedya/rustyfiles` | the original project (read only) |

## Branches

* `main` — a plain mirror of `upstream/main`. Never commit port work here.
* `macos` — the macOS port (the fork's default branch). All port commits live here.

## Upstream also has a macOS app now

Upstream added its own macOS app beside the Windows one: a Swift/AppKit interface in `macos/`,
a UniFFI bridge in `crates/rf-mac`, its own packaging and updater, and a workspace that excludes
those from the Windows build. That app is **not** Brysk: ours is the GPUI app in `crates/rf-app`
with the native layer in this fork's `crates/rf-mac`, `packaging/macos` and `scripts/`.

Do not merge `upstream/main` into `macos` wholesale. Such a merge would add a second macOS app,
replace files under `crates/rf-mac`, and collide with the fork's interface work in `rf-app`. The
older merge instructions in this repository applied when upstream was Windows-only.

## Bringing upstream work in

Fetch first:

```sh
git fetch upstream --prune
./scripts/sync-upstream.sh          # fetch + fast-forward main only
```

Then choose commits that are useful to Brysk and cherry-pick them onto a sync branch:

```sh
git switch -c sync/upstream-YYYY-MM-DD macos
git cherry-pick -x <sha>
```

`-x` records the upstream commit in the message, so a later reader can find the original
discussion and diff. Resolve Mac differences in the cherry-pick, then commit the adaptation with
the rest of that change (or in a short follow-up that names the upstream commit).

Useful starting filters:

```sh
# commits that touch shared code
git log --oneline <last-sync>..upstream/main -- crates/rf-core crates/rf-archive crates/rf-player crates/rf-app

# commits that only touch Windows-only code: usually skip
git log --oneline <last-sync>..upstream/main -- crates/rf-win
```

### What usually ports

* `rf-core` rules and tests: sorting, formatting, search filters, transfer maths, history.
* `rf-archive` and `rf-player` behaviour that is not tied to a Windows API.
* `rf-app` fixes in shared UI (menus, details/grid/columns, settings, preview, status center),
  **after** checking that the fork has not already solved the same issue differently.
* Translations and strings can be taken with their code, but a locale file may need only the new
  key: the fork's files have diverged from upstream's.

### What usually does not

* Windows shell work: `dock`, `shell`, `snip`, `tray`, `vfiles`, `dialog_reg`, `default_fm`,
  Explorer registrations, WSL specifics, Win32 dialogs and materials.
* Upstream's Swift app, its `crates/rf-mac` bridge, `macos/`, `vendor/velopack` and its packaging.
* Windows-only settings pages and updater paths. Brysk uses Sparkle and its own native settings.

`rf-win/src/lib.rs` is the place to gate a new Windows module with `#[cfg(windows)]`. If shared
`rf-app` code starts calling a new `rf_win::…` function, give `rf-mac` a real implementation or a
typed stub and keep the cfg shape of the neighbouring calls.

### After a sync

```sh
cargo check -p rf-app -p rf-core -p rf-mac
cargo test -p rf-core -p rf-mac
cargo test -p rf-app --lib        # some Windows-path tests are known to fail on macOS
```

Then run the app from a debug bundle (`./scripts/build-macos.sh`) when the change touches the
interface. Commit the sync branch and merge it into `macos` once the checks pass.

## Sync log

### 2026-11-28 — first sync after the upstream macOS port

Base: `201ca7b` (2026-11-17). Upstream: `c8aa2061` (543 commits). Brought selectively:

* core: Explorer name ordering for signs/digits, `~` expansion, average copy speed, Unix root
  names, Windows-only test gating, search by kind/extension (`namefilter`, `search_kinds`).
* app: size shown once, menu fixes (empty submenu, right-click while open, off-screen submenu),
  wheel occlusion, preview resize handle, preview scrollbar, property-column dividers, column
  header resizing, compact row size, joined selection pills, short-size string, time-left string,
  settings search by English names, split-pane divider, menu scrolling, grid pictures at the
  screen's pixels, Tab through renames, quick-click pairing, tab close in place, new tab from
  Settings/Trash, archive-as-file when picking, folder measurement for a Size sort, rename while
  copying guard.
* macOS adaptations: kind/extension filters in `rf-mac`'s indexer and walk, Dashboard searches
  every indexed drive, Get Info copy buttons.

Deliberately not merged: the upstream Swift app and its `rf-mac`, Windows dock/shell and Explorer
theme work, Velopack, and the Windows-only toolbar/settings pages.

## Windows build

Not a target of this fork. `rf-win`'s Windows modules remain in the tree and are still written
against Win32; they are only compiled on Windows, and the fork does not keep the Windows build
green.
