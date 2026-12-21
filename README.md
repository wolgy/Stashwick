# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

**English** · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

A free, open-source desktop Git client for working across many repositories and worktrees at once, with JetBrains-style Git tools. Use it alongside an editor with basic Git support (Zed, Helix, Neovim…).

- **Many repos and worktrees in one window.** The sidebar lists every repo in your workspace with its linked worktrees under it, each showing its branch, changes and ahead/behind. Create, open, lock, move and remove worktrees from the app.
- **JetBrains-style Git tools.** Stage single lines or hunks, browse the commit graph, resolve conflicts in a 3-way merge tool, squash commits (even non-adjacent ones), and switch branches from a searchable popup.
- **No account, no subscription, no telemetry.** GPL-3.0. It runs your installed `git`, so your existing config, SSH keys, credential helpers, hooks and signing all work as usual.

Built with Tauri 2 (Rust) and Svelte 5. The installer is about 2–5 MB.

## Highlights

- **One workspace for many repositories.** Fetch All / Pull All (fast-forward only; anything risky is skipped), an overview of what needs attention, sections for large workspaces.
- **A worktree per task, start to finish.** Create one with your `.env` files copied in; review everything it changed since it forked, file by file, ticking off what you've read; land it with a merge, squash or rebase and remove the worktree and branch. Made for running several coding agents side by side.
- **Rewrite history without fear.** Squash non-adjacent commits, fix up an older commit, interactive rebase with no editor, undo commit; commits already on the shared main branch are refused.
- **Pushes that explain themselves.** A rejected push lists the commits you lack and who wrote them; a force push is pinned to what you saw and never hits a protected branch.
- Also: line and hunk staging, a 3-way merge tool, word-level and image diffs, blame with line history, a commit graph drawn like IntelliJ IDEA's with clickable `#123` and tracker links, Create Pull Request from a branch, `stashwick .` from a terminal, 7 languages.

Everything it does, area by area, with the keyboard shortcuts: **[user guide](guide/README.md)** (English).

## Install

Download the installer for your platform from the [Releases](https://github.com/wolgy/Stashwick/releases) page:

- **macOS**: `.dmg` (Apple Silicon and Intel)
- **Windows**: `.msi` or `-setup.exe`
- **Linux**: `.deb`, `.rpm` or `.AppImage`

Stashwick needs `git` 2.36 or later installed and on your PATH (Ubuntu 22.04 ships 2.34: get a newer one from the `git-core` PPA). With an older git it warns at startup, and worktrees aren't listed.

The builds are not code-signed yet, so on first launch:

- **macOS** may say the app "is damaged" or "can't be opened". Right-click the app → *Open*, or run `xattr -cr /Applications/Stashwick.app` once.
- **Windows** SmartScreen: click *More info → Run anyway*.

To build it yourself, see [CONTRIBUTING.md](CONTRIBUTING.md).

### Command line

Where to get the `stashwick` command on each platform: [user guide → Command line](guide/README.md#command-line).

```sh
stashwick .               # the repository you are in (any folder or file inside it)
stashwick ~/code/api      # another one
stashwick                 # same as `stashwick .`
```

## License

GPL-3.0-only. See [LICENSE](LICENSE).
