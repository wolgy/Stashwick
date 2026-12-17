# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

**English** · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

A free, open-source desktop Git client for working across many repositories and worktrees at once, with the Git tools from JetBrains IDEs. Use it alongside an editor with basic Git support (Zed, Helix, Neovim…).

- **Many repos and worktrees in one window.** The sidebar lists every repo in your workspace with its linked worktrees under it, each showing its branch, changes and ahead/behind. Create, open, lock, move and remove worktrees from the app.
- **JetBrains-style Git tools.** Stage single lines or hunks, browse the commit graph, resolve conflicts in a 3-way merge tool, squash commits (even non-adjacent ones), and switch branches from a searchable popup.
- **No account, no subscription, no telemetry.** GPL-3.0. It runs your installed `git`, so your existing config, SSH keys, credential helpers, hooks and signing all work as usual.

Built with Tauri 2 (Rust) and Svelte 5. The installer is about 2–5 MB.

## Features

| | |
|---|---|
| **Workspaces & repositories** | Group repos into workspaces. Switch from the sidebar or with `Ctrl/⌘+1…9`. `Ctrl/⌘+C` copies the name of the repository, worktree, branch or tag you last clicked; right-click menus also have *Copy Name*, *Copy Branch Name* and *Copy Path*. Each repo shows its branch, ahead/behind, change count and merge/rebase state. *Scan Folder…* adds every repo it finds under a folder. Drag repos to reorder them, or sort by name, path or last modified (newest first) from the workspace menu. |
| **Sections** | For a workspace with many repos: right-click a repo → *Move to Section…* to put it under a named heading in the sidebar (or drag it under one). Click a heading to fold it; a folded section shows a dot when one of its repos or worktrees is behind, diverged, in conflict or failed its last fetch. Right-click a heading for *Section Overview*, *Fetch All in Section*, *Pull All in Section*, rename, reorder or *Delete Section* (its repos stay in the workspace). `Ctrl/⌘+1…9` count the repos as the sidebar shows them, folded sections left out. A workspace without sections looks as before. |
| **Fetch All / Pull All** | From the workspace menu, or `Ctrl/⌘+Shift+F` / `Ctrl/⌘+Shift+T`. *Fetch All* runs `git fetch --all --prune` in every repository of the workspace, four at a time. *Pull All* fetches each repository once, then fast-forwards it and each linked worktree shown in the sidebar (`git merge --ff-only` with the upstream). It skips a checkout that is detached, has no upstream, has a merge or rebase in progress, or has diverged (that needs a merge or rebase); nothing is stashed, and if local changes would be overwritten git refuses. Progress shows in the status bar; when it finishes, one message sums up what was updated, up to date, skipped or failed. The reasons go to the Console, and a repository whose fetch or pull failed gets a ⚠ in the sidebar. |
| **Workspace overview** | *Workspace Overview* in the workspace menu opens an *Overview* tab with a table of every repository and linked worktree in the workspace: branch and upstream, changes, ahead/behind, merge/rebase state, last commit time and the last Fetch All / Pull All problem. A coloured dot marks what needs attention (conflicts or a merge in progress, diverged, behind, uncommitted changes); hover it for the reasons. Rows that need attention come first; click a column header to sort by name, branch, changes or last commit. Each row has *Open* (or double-click), *Fetch*, *Pull* (fast-forward only), *Compare* (its branch against the remote's default branch or `main`/`master`, since the merge base), *Review* (see *Review a worktree*) and *Editor*. |
| **Clone & init** | *Clone…* (under the repository list) clones a URL or local path into a folder you pick; the folder name defaults to the repository name. *Init…* runs `git init` in a folder (your `init.defaultBranch` applies), or just adds it if it already is a repository. The new repo is added to the workspace and selected. |
| **Worktrees** | The ⧉ button before the branch in the toolbar shows the current worktree. Clicking it (or the Branches popup, or a repo's right-click menu) lists every worktree with its branch and whether it is locked or missing. From there you can create one (new branch, existing branch, remote branch or detached), open it in Stashwick or your editor, lock or unlock it, move it, remove it, or prune stale entries. *Remove…* deletes the worktree's folder and, unless you untick *Also delete branch*, its branch (an unmerged branch asks before it is force-deleted); a branch checked out in a linked worktree has *Delete Branch and Worktree…* in its right-click menu instead of *Delete*. A branch checked out in another worktree is marked ⧉. *Checkout* on that branch offers to switch to its worktree, and the right-click menu has *Checkout in New Worktree…*. In the sidebar, each repo's linked worktrees are listed under it with their branch, changes and ahead/behind; click one to open it, right-click for more, or fold them away with ▸. A worktree whose folder is gone is left out of the sidebar, the Overview and Pull All; the Worktrees list still shows it as missing, to prune it. *Settings → Hide worktrees in these folders* keeps chosen folders' worktrees out of the sidebar. |
| **Review a worktree** | *Review Changes* on a linked worktree (its right-click menu in the sidebar, the Worktrees list, the Overview's *Review* button) or on the current checkout (*Review* in the toolbar or the Compare tab) opens the Compare tab with A = the base branch (the remote's default branch, else `main`/`master`; pick another A any time) and B = the worktree's working tree: everything it changed since it forked, committed, uncommitted and untracked. When the worktree is on the base branch itself, the tab says so. Tick *Viewed* on each file you have read (or press `Space` in the list, `v` anywhere); the list header counts *3/12 viewed* and *Hide viewed* leaves only the rest. `n` / `p` open the next / previous file not viewed yet, `↑` / `↓` move through the list. A file's mark goes away by itself when its change is different from the one you marked (the agent edited it again). Marks are kept on this computer per worktree, A and B, and forgotten when the worktree is removed. |
| **Finish a worktree** | *Finish Worktree…* on a linked worktree (sidebar right-click menu, the Worktrees list, the Overview's *Finish…*, or *Finish…* in the toolbar while you are in one) lands its branch on a target branch, by default the local base branch. Pick *Merge* (with or without `--no-ff`), *Squash* (one commit; its message is prefilled from the branch's commit subjects and can be edited) or *Rebase then fast-forward*, and what to do after: remove the worktree, delete the branch (on by default) and push the target. First it checks that the worktree has no uncommitted or untracked files (it offers to open it to commit) and that no merge or rebase is in progress there or where the target is checked out. The target is updated where it is checked out (that checkout must have no uncommitted changes). If no worktree has it, a fast-forward moves the branch directly; a merge commit or squash checks it out in the main worktree first, if that is clean (the dialog says so). Each step goes to the Console. On a conflict it stops and leaves the merge or rebase for the banner and the conflict resolver; the worktree and branch are kept, and you run *Finish Worktree…* again once it is resolved. Only after success is the worktree removed (`git worktree remove`; forcing asks first) and the branch deleted: after a merge or rebase only if the target contains it (`-d`), after a squash with `-D`, because the branch's own commits are not in the target. |
| **Commit panel** | Staged / Changes / Unversioned / Conflicts groups. *🗀 Folders* shows the files as a directory tree (also in the Log's changed files); right-click or hover a folder to stage, unstage or roll back everything in it. Stage, unstage or roll back whole files, **single hunks, or individual lines** (click the line numbers, Shift-click for a range). Right-click unversioned files or folders → *Add to .gitignore…* to ignore the file, its folder or its extension (`*.ext`), in `.gitignore` or only locally in `.git/info/exclude`. Amend, sign-off, *Commit and Push…* |
| **Diff viewer** | Side-by-side or unified. A changed line is shown as modified (blue) with its changed words highlighted, in JetBrains' colours: replaced words blue, inserted green, deleted grey. The words are compared across the whole changed block, so text that moved to the next line still matches; Chinese, Japanese and Thai are compared a character at a time. In side-by-side a modified line sits on the same row as its old version; lines with no counterpart stay deleted or added. Unchanged lines between the changes are folded into a *N unchanged lines* row: click it to show them, or *Show Whole File*. *Annotate* shows git blame of both sides beside the lines. |
| **Annotate (blame)** | Right-click a tracked file in the commit panel → *Annotate with Git Blame*. In the Log, right-click a changed file to annotate it at that commit. (*Annotate* in a diff shows the blame of both sides in the diff itself: the parent and the commit, HEAD and the index, the index and the working tree.) The file opens in an *Annotate* tab with the date, author and short hash next to each run of lines from one commit; newer commits are tinted stronger and uncommitted lines are green. Hover for the commit, click for its full message, double-click or *Show in Log* to select it in the Log, and *Annotate Previous Revision* to see the file before that commit (*◀ Back* returns). Follows renames. Binary files and files over 8 MB are not annotated; longer files only up to line 50,000. |
| **Compare** | Compare two branches, tags or commits in a *Compare* tab. Right-click a branch or tag (Branches popup, Log) → *Compare with Current*, or a commit in the Log → *Compare with Current* / *Compare with Working Tree*; with two commits selected, *Compare These 2 Commits*. *Compare Branches…* in the Branches popup starts from `main`/`master` against the current branch. Change either side (A or B) with a searchable picker, swap them, or pick *Working tree* as B to include uncommitted and untracked files. *Changes since merge base* (the default for branches) shows only what B added since it forked from A; *Direct diff* shows everything that differs. The tab lists the commits only in B and only in A (click one to show it in the Log) and the changed files, with renames and the folder view; click a file for its diff. Unrelated histories fall back to the direct diff. |
| **Log** | Commit graph with lanes (commits already in `main`/`master` or a remote's default branch, locally or on a remote, are grey; unmerged work is coloured), branch/remote/tag labels, filters for branch, text, author and path, and a virtualized list that handles large histories. Commits are sorted *By Date* (newest first across all branches, like IntelliJ IDEA and VS Code's Git Graph) or *Topologically* (each branch's commits kept together); pick one in the filter bar. Details panel shows changed files (click one to see its diff) and every branch and tag on the commit, also the labels that don't fit in its row. |
| **Commit context menu** | Copy the hash, subject, full message or the changes as a patch (`git format-patch`, for `git am`). *Undo Commit* on the last commit (a soft reset: its changes are staged again). Edit commit message (`F2`; HEAD is amended in place, older commits are rewritten). *Fixup Commit…* folds the staged changes into the commit and keeps its message (HEAD is amended; for an older commit the commits after it are rewritten, unstaged changes are kept, and aborting a conflict leaves the branch as it was). Interactively rebase from here, checkout revision, new branch, worktree or tag here, cherry-pick, revert, reset (soft/mixed/keep/hard), merge into current, rebase current onto. *Open Commit on Remote* opens it on GitHub, GitLab, Bitbucket, Azure DevOps, Gitea and the like (the current branch's remote, else `origin`). |
| **Squash commits** | Select several commits in the Log (`Ctrl/⌘`-click, `Shift`-click), right-click → *Squash N Commits…*, and edit the combined message. They don't have to be adjacent: later ones move up to the oldest, and the commits in between are replayed after it. Uncommitted changes are stashed and restored automatically. If a conflict stops it, use the rebase banner as usual. |
| **Interactive rebase** | Right-click a commit in the Log → *Interactively Rebase from Here…* to rewrite it and the commits after it. The list runs oldest first; give each commit an action (*pick*, *reword*, *edit*, *squash*, *fixup*, *drop*; or press `P R E S F D`) and drag rows (or `Alt+↑/↓`) to reorder them. Reword edits the message in place; squash and fixup combine a commit into the kept one above it, and squash opens a combined message prefilled from the commit messages. It shows how many commits you'll end up with, marks commits already pushed, and *Start Over* resets the list. No editor opens. *edit* stops the rebase so you can amend the commit; conflicts stop it too. Continue, skip or abort from the rebase banner. Uncommitted changes are stashed and restored. History with merge commits isn't supported. |
| **Branches popup** (`Ctrl/⌘+B`) | Fuzzy search over branches and tags; checkout (remote branches get a local tracking branch); new branch from…; merge; rebase; push; rename; delete. |
| **Tags** | The Branches popup lists tags with their commit, date and whether they are annotated (they are also under *Tags* in the Log's branch tree). Right-click a tag to check it out (detached HEAD, after a warning), create a branch from it, show its commit in the Log, copy its name, push it to a remote, or delete it locally or on a remote. *New Tag…* can push the new tag right away. |
| **Push dialog** (`Ctrl/⌘+Shift+K`) | Shows the outgoing commits first. Publishes new branches with upstream. Optional `--force-with-lease`. |
| **Remotes** | *Remotes…* in a repo's right-click menu or the Branches popup lists each remote with its fetch and push URLs. Add a remote (and fetch it), rename it (its remote-tracking branches and upstreams follow), change its URL or set a separate push URL, or remove it. |
| **Conflict resolver** | 3-way merge: Yours \| Result \| Theirs. Non-conflicting changes are applied automatically. For each conflict pick left, right, both (either order), base, or edit the text by hand. Handles binary files and modify/delete conflicts. |
| **Merge / rebase / cherry-pick state** | A banner with *Resolve*, *Continue*, *Skip* and *Abort*. |
| **Stash** | Stash (optionally including untracked files), then pop, apply or drop. |
| **Command line** | `stashwick .` in a terminal opens the repository you are in, `stashwick path/to/repo` another one, in the Stashwick that is already running if there is one. See [Command line](#command-line). |
| **Editor integration** | Double-click a file or use *Open in Editor* (`zed` by default; configurable). |
| **Console** | Every git operation and its output, for when something goes wrong. |
| **Languages** | English, 简体中文, 日本語, 한국어, Español, Français and Deutsch. The app uses your system's language; *Settings → Language* picks another. git's own messages in the Console stay in English. |

The app watches the selected repository or worktree and refreshes as soon as its files, branches or HEAD change on disk, so edits from Zed, a terminal or a coding agent show up right away. The other rows in the sidebar are not watched, which keeps the app idle in the background: they refresh when you switch back to the app, every 90 seconds while it is focused, after Stashwick's own operations, and (for worktrees of the selected repository) when its branches or HEAD change. Hover a row's change count to see when it was read. A row counts at most 10,000 changed files (shown as `10000+`), so a folder of untracked files can't make every refresh slow. Ignored folders at the top of a repository (`node_modules`, `target`…) and git's own housekeeping don't trigger a refresh. *Settings → Watch files for changes* turns this off; the app then refreshes when you switch back to it and every few seconds while focused.

### Keyboard shortcuts

| | |
|---|---|
| `Ctrl/⌘+K` | Commit panel (focuses the message box) |
| `Ctrl/⌘+Enter` | Commit (in the message box) · `+Shift` = commit and push |
| `Ctrl/⌘+Shift+K` | Push |
| `Ctrl/⌘+T` | Pull (right-click *Pull* to choose merge/rebase) |
| `Ctrl/⌘+Shift+F` | Fetch All (every repository in the workspace) |
| `Ctrl/⌘+Shift+T` | Pull All (fast-forward only, every repository and worktree in the workspace) |
| `Ctrl/⌘+B` | Branches popup |
| `Ctrl/⌘+L` | Log |
| `Ctrl/⌘+1…9` | Switch repository |
| `F5` / `Ctrl/⌘+R` | Refresh |
| File list: `↑ ↓` · `Space` (stage/unstage) · `Enter` (open / resolve) | |

## Install

Download the installer for your platform from the [Releases](https://github.com/wolgy/Stashwick/releases) page:

- **macOS**: `.dmg` (Apple Silicon and Intel)
- **Windows**: `.msi` or `-setup.exe`
- **Linux**: `.deb`, `.rpm` or `.AppImage`

Stashwick needs `git` installed and on your PATH.

The builds are not code-signed yet, so on first launch:

- **macOS** may say the app "is damaged" or "can't be opened". Right-click the app → *Open*, or run `xattr -cr /Applications/Stashwick.app` once.
- **Windows** SmartScreen: click *More info → Run anyway*.

To build it yourself, see [CONTRIBUTING.md](CONTRIBUTING.md).

### Command line

```sh
stashwick .               # the repository you are in (any folder or file inside it)
stashwick ~/code/api      # another one
stashwick                 # same as `stashwick .`
```

A repository that isn't in any workspace is added to the active one; one in another workspace switches to it. A linked worktree opens under its main repository, like *Open in Stashwick*. If Stashwick is already running, it gets the path and comes to the front; no second window opens. The terminal returns right away, and closing it doesn't quit Stashwick. A path that isn't in a git repository is reported in the app (and in the terminal on macOS and Linux).

- **macOS**: click *Settings → Install Command Line Tool…*. It writes a small `stashwick` script that runs the app with the path, into the first of `~/.local/bin`, `/opt/homebrew/bin` and `/usr/local/bin` that is on your PATH and that it can write to. It never asks for an administrator password: if none of them can be written to, it shows the `sudo ln -s …` command to run yourself. Install it again after you move Stashwick.app.
- **Linux**: the `.deb` and `.rpm` packages install the `stashwick` command (`/usr/bin/stashwick`), so `stashwick .` works right away. For the AppImage, add an alias to your shell profile, e.g. `alias stashwick=~/Applications/Stashwick.AppImage` (*Settings* shows the line with your path).
- **Windows**: run the app with the folder, e.g. `& "C:\path\to\stashwick.exe" .` in PowerShell, or add its folder to your PATH and run `stashwick .`. *Settings* shows the exact path.

## Notes

- **Credentials**: Stashwick never prompts for passwords. Fetch, pull and push over HTTPS use your credential helper (macOS Keychain, Git Credential Manager on Windows, `libsecret`/`store` on Linux). SSH uses your agent. If a push fails with an authentication error, run `git push` once in a terminal so the helper stores the credentials.
- **PATH on macOS**: GUI apps don't inherit your shell's PATH. Stashwick adds `/opt/homebrew/bin`, `/usr/local/bin` and `~/.local/bin` itself. If `git` or `zed` lives somewhere else, set the full path in Settings.
- **File watching on Linux** uses inotify, which limits how many folders can be watched (`fs.inotify.max_user_watches`). A repository that hits the limit is checked every few seconds instead, with a note in the Console; raise the limit and restart Stashwick to watch it again.
- **Settings and workspaces** are stored in `config.json` in the OS config directory (`~/Library/Application Support/dev.stashwick.app/`, `%APPDATA%\dev.stashwick.app\`, `~/.config/dev.stashwick.app/`).

## Roadmap

See [ROADMAP.md](ROADMAP.md). Next up: trying the app on Windows and Linux, screenshots, and a better stash (stash selected files, view a stash's diff, apply one file).

## License

GPL-3.0-only. See [LICENSE](LICENSE).
