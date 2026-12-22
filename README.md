# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

**English** · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

A Git client for working across many repositories and worktrees at once, with JetBrains-style tools. Free and open source. Made to sit next to an editor with little Git support, such as Zed, Helix or Neovim.

<img src="media/worktree.svg" alt="A worktree from start to finish: create it, review it, squash it into master, remove it" width="100%">

**Many repositories, one window.** Every repository in a workspace, with its worktrees under it, shows its branch, changes and ahead/behind. Fetch or pull them all at once; pulls only fast-forward.

![The workspace Overview: three repositories and two worktrees, one stopped in a merge](media/overview.png)

**A worktree per task.** Create one with your `.env` files copied in, review what it changed file by file, then merge, squash or rebase it back and remove it. Handy for running several coding agents side by side.

![Review of a worktree: its commits and the files changed since it forked, ticked off as read](media/review.png)

**JetBrains-style tools.** Stage single lines, resolve conflicts in a 3-way merge tool, browse the Log with its branch tree and graph, and see the history of any lines.

![The 3-way merge tool on a conflict in git's documentation](media/merge-tool.png)

**History edits that can't hurt the shared branch.** Squash commits that aren't next to each other, fix up or reword old ones, rebase interactively. Commits already on the remote's main branch are never rewritten, and a force push only goes through if the remote is where you last saw it.

![Interactive rebase: a fixup moved under the commit it fixes](media/rebase.png)

**Your own git.** It runs the `git` you have installed, so your config, SSH keys, credential helpers, hooks and signing work as usual. No account, no telemetry.

Every feature and keyboard shortcut: **[user guide](guide/README.md)**.

## Install

Download from [Releases](https://github.com/wolgy/Stashwick/releases) (2–5 MB):

| macOS | Windows | Linux |
|---|---|---|
| `.dmg` (Apple Silicon, Intel) | `.msi` or `-setup.exe` | `.deb`, `.rpm` or `.AppImage` |

- **Needs `git` 2.36 or later** on your PATH. Ubuntu 22.04 ships 2.34: get a newer one from the `git-core` PPA.
- **Not code-signed yet.** On macOS, right-click the app → *Open* (or run `xattr -cr /Applications/Stashwick.app` once). On Windows, click *More info → Run anyway*.
- **From a terminal:** `stashwick .` opens the repository you are in ([setup per platform](guide/README.md#command-line)).

To build it yourself, see [CONTRIBUTING.md](CONTRIBUTING.md). License: GPL-3.0-only.
