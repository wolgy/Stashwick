# Roadmap

Stashwick's goal: a free, open-source Git client with the JetBrains Git workflow, built for working across many repositories and worktrees at once. No account, no subscription, no telemetry.

Sizes are rough: **S** = a day or two, **M** = about a week, **L** = more.

## Done, in the next release

Built on `main`, not released yet:

- **Easy to try:** Clone and Init, a Remotes panel, CI that runs the tests on Linux, macOS and Windows.
- **What other clients have:** Annotate (git blame), Compare branches, tags and commits, an interactive rebase dialog, tag management, Add to .gitignore.
- **Many repos and agent worktrees:** workspace Fetch All, Pull All and Overview; Review Changes for a worktree with viewed marks; Finish Worktree (merge, squash or rebase, then clean up); file watching instead of polling; the `stashwick .` command line.

## Next

| | Item | Why |
|---|---|---|
| M | **Try the app on Windows and Linux** and fix what breaks; say in the README which platforms are tested | CI runs the backend tests there, but nobody has used the app itself on those systems. |
| S | **Screenshots and a short GIF** in the README | People decide in seconds. A table of features doesn't show the app. |

## Better stash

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
