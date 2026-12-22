# Project lineage and upstream

Çanta is an enhanced macOS fork of [Chanta](https://github.com/rexmont/brysk), which is
itself a macOS rework of [rustyfiles](https://github.com/gelenmedya/rustyfiles). Çanta
keeps the shared Rust crates (`rf-core`, `rf-app`, …), the GPUI interface and the native
macOS layer (`rf-mac`, exposed on macOS through the `rf-win` façade). It is not
affiliated with or endorsed by the upstream authors.

## Remotes

| Remote | URL | What it is |
| --- | --- | --- |
| `origin` | `https://github.com/pishguy/chanta` | this project (push here) |
| `chanta` | `https://github.com/rexmont/brysk` | the macOS project Çanta was forked from (read only reference) |
| `upstream` | `https://github.com/gelenmedya/rustyfiles` | the original project (read only reference) |

## Branches

* `main` — Çanta's release branch (the default).

## What Çanta changes over Chanta

* Rebranding to **Çanta** (`chanta` in paths and bundle identifiers:
  `com.pishguy.chanta`, executable `chanta`, helper `chanta-finder-agent`).
* Own Sparkle signing key and update feed in this repository, so installed copies
  update from `pishguy/chanta` releases.
* Aero-glass interface work (configurable colours, gradients, glass/blur/opacity, text
  colour and font), dual-sidebar split panes, volume progress bars, network discovery,
  Win7-style transfer dialog, transfer log and pause controls.
* Embedded `ntfsmac` runtime for NTFS read/write mounting without a separate install, and
  sidebar mounting status.
* Menu-bar tray Desktop tree with hierarchical folders.
* Terminal panel improvements (resizable height, font/size settings, selection,
  clipboard, filled blinking cursor) and `Enter` opens items while `Cmd+←/→` navigate
  history.

## Bringing fixes from upstream

Fetch first:

```sh
git fetch upstream --prune
git fetch chanta --prune
```

Then cherry-pick useful commits onto a branch created from `main`, resolving macOS
differences. Keep the original MIT copyright notices in `LICENSE` and `NOTICE`.

The old upstream notes about Chanta's `main` mirror and `macos` branch no longer apply
to this repository: Çanta publishes from `main`.
