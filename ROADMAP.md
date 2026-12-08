# Roadmap

Stashwick's goal: a free, open-source Git client with the JetBrains Git workflow, built for working across many repositories and worktrees at once. No account, no subscription, no telemetry.

The order below is about what would make someone switch from another client. First make it safe and easy to try, then cover what other clients already do, then go further on what Stashwick is for.

Sizes are rough: **S** = a day or two, **M** = about a week, **L** = more.

## 1.2 · Easy to try, easy to trust

Someone coming from Fork, SourceTree or GitHub Desktop should be able to install it, clone a repo and trust it with their work in the first five minutes.

| | Item | Why |
|---|---|---|
| M | **Clone and Init** (URL, folder, then open it) | The first thing a new user does. Today you need a terminal for it. |
| S | **Manage remotes**: add, rename, remove, change URL | Needed for forks and self-hosted servers without a terminal. |
| M | **Test on Windows and Linux** and fix what breaks; say in the README which platforms are tested | The installers exist, but only macOS has been used for real work. |
| S | **Screenshots and a short GIF** in the README | People decide in seconds. A table of features doesn't show the app. |

## 1.3 · What other clients already have

The features people use every week in their current client. If one is missing, they go back.

| | Item | Why |
|---|---|---|
| M | **Blame / Annotate** in the diff viewer, click a line to open its commit | JetBrains users use *Annotate* all the time. |
| M | **Compare branches / compare with any commit** (files and diff between two refs) | Needed to review a branch before merging. |
| L | **Interactive rebase dialog**: reorder, reword, squash, fixup, drop in one list | Squash and reword exist already. This makes it one complete tool, like JetBrains. |
| S | **Tags**: list, delete, push a single tag, checkout | Create exists; the rest is missing. |
| S | **Add to .gitignore** from the file list | Small, but users expect it. |

## 1.4 · Many repos and agent worktrees

This is where Stashwick should be better than the others. Fork, GitKraken, Tower and SmartGit handle worktrees, but the free clients do little here, and none of them is built around reviewing work from many worktrees at once.

| | Item | Why |
|---|---|---|
| M | **Workspace actions**: fetch all, pull all; a workspace overview with every repo and worktree, its changes and ahead/behind | One look tells you what needs attention. |
| M | **Review a worktree**: diff its branch against its base (merge-base), mark files as viewed; all local | The main job when a coding agent works in a worktree: read what it did. |
| M | **Finish a worktree** in one step: merge or squash into the base branch, then remove the worktree and branch | Today this takes several separate actions. |
| M | **File watching instead of polling** | Faster refresh and less CPU with dozens of repos and worktrees open. |
| S | **`stashwick` command line**: `stashwick .` opens the current repo | Natural for Zed, Helix and Neovim users who live in a terminal. |

## 1.5 · Better stash

Most of what JetBrains' Changelists and Shelf give you, using Git's own stash.

| | Item | Why |
|---|---|---|
| S | **Stash selected files** (or lines) instead of everything | Put one piece of work aside and keep the rest. |
| S | **View a stash's diff** before applying it | Know what you're about to bring back. |
| S | **Apply one file** from a stash | Take only the part you need. |

## Later

Auto-update, signed builds (Apple notarization, Windows code signing), submodules (show, update, open as a repo), Git LFS support, image diffs, better performance on very large repositories.

## Not planned

- Accounts, subscriptions, telemetry, or anything that needs a sign-in to work.
- Features that send your code to an outside service.

Ideas and votes are welcome in [Issues](https://github.com/wolgy/Stashwick/issues).
