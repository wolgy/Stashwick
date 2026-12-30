# Contributing to Stashwick

Bug reports, ideas and pull requests are welcome. For larger changes, please open an issue first so we can agree on the approach.

By contributing you agree that your contributions are licensed under the project's license, GPL-3.0-only.

## Build from source

Prerequisites: [Rust](https://rustup.rs), [Bun](https://bun.sh) 1.4+ (package manager, script runner and frontend test runner; Node.js is not needed), and the [Tauri system dependencies](https://tauri.app/start/prerequisites/) (Xcode CLT on macOS, WebView2 + MSVC build tools on Windows, `libwebkit2gtk-4.1-dev` etc. on Linux).

```sh
bun install
bun run app:dev          # run with hot reload while working on the UI
bun run app:build        # installers land in src-tauri/target/release/bundle/
```

## Checks

Run these before opening a pull request:

```sh
bun run check            # svelte-check + TypeScript
bun run format           # prettier and rustfmt (format:check only checks)
bun run test             # frontend tests (tests/*.test.ts) and backend tests
                         # (they create temporary git repos); or test:ui / test:rust alone
```

### Layout check

The tests don't render the UI. After changing a dialog, menu, panel or view, or a colour, check that nothing gets lost with a lot of data or in a small window, and that all text is readable (macOS or Linux, with `cargo` and `bun`):

```sh
bun run check:layout                    # every scene; about 5 minutes
bun run check:layout --only 'dialog:'   # the scenes whose name contains this
bun run check:layout --webkit           # in WebKit, as on macOS and Linux (once: bunx playwright install webkit)
bun run check:layout --self-test        # checks the checker: puts two bugs in the page and expects both to be found
```

It opens every dialog, menu, panel and view on made-up repositories (hundreds of branches, tags and files, 100-character names, 60 repositories), in the smallest window, the default one, and in German, and reports controls out of reach, covered or cut off, and text cut off without an ellipsis. In the default window, in the light and the dark theme, it also reports text with a contrast below 4.5:1 (WCAG AA), with the mouse over each kind of row and button too. The report and a picture of each scene with a problem are in `/tmp/stashwick-layout/out`; look at the picture before fixing something. The exit code is 1 while there are problems.

Colours come from the variables at the top of `src/app.css`. `--accent` and `--danger` are for backgrounds and borders; text in those colours uses `--accent-text` and `--danger-text`.

A new dialog, menu, panel or view gets an entry in `scripts/layout/scenes.ts`; a new kind of large data goes in `scripts/layout/repos.ts`.

## Code map

```
src-tauri/src/git/       every git operation, one module per area (status, diff, log, branches, rebase, finish…),
                         each with its tests; mod.rs runs git (fixed settings, option-like names refused)
src-tauri/src/patch.rs   unified-diff parser and partial-patch builder for hunk/line staging
src-tauri/src/watch.rs   file watching: which changes count, debouncing, repo-changed events
src-tauri/src/cli.rs     `stashwick [path]` command line: arguments, detaching from the terminal, macOS install script
src-tauri/src/lib.rs     Tauri commands (thin wrappers), the str_enum! macro, IPC errors
src-tauri/src/config.rs  reading and saving the config file (an unreadable one is moved aside)
src-tauri/src/launch.rs  opening editors, terminals and web pages: command words, detached spawning
src/lib/bindings/        TypeScript types of the IPC structs and enums, written by `cargo test` (ts-rs): don't edit
src/lib/store.svelte.ts  app state, refresh, op() / opOutcome() wrappers (busy/console/toasts), workspaces
src/lib/actions.ts       branch/tag/commit/compare/… flows with their dialogs
src/lib/syncActions.ts   fetch, pull, push (one repository or the whole workspace)
src/lib/worktreeActions.ts  new / remove / move / finish worktrees
src/lib/menus.ts         the branch, tag and worktree context menus
src/lib/*.ts (others)    pure helpers with tests in tests/: paths, rebasePlan, logColumns, selection…
src/lib/graph.ts         commit-graph lane layout
src/lib/diff3.ts         Myers line diff + 3-way merge for the conflict resolver
src/components/          Sidebar, CommitView, DiffView, LogView (with LogBranchTree, CommitDetails), BranchesPopup,
                         MergeTool, Panels, Overlays
src/lib/i18n/            translations: t(), the English messages (en/) and one folder per language
src-tauri/src/i18n.rs    msg!: backend messages for the user, sent as keys
src-tauri/src/bridge.rs  the commands over HTTP for scripts/media (the README's pictures) and scripts/layout (the layout check); only with --features screenshots
```

## Documentation

- **`guide/README.md`** (English): what each feature does and how to use it, the keyboard shortcuts and notes. A new or changed feature is described here.
- **`README.md` and its translations**: what Stashwick is, a short list of highlights, and how to install it. Change them only when a highlight changes, in every language.
- **`media/`**: the READMEs' pictures, made by scripts from the real app on git/git, never by hand. After a change that shows in them, make them again (macOS or Linux, with `cargo` and `bun`):

  ```sh
  scripts/media/setup.sh           # once: git/git with two worktrees (one mid-merge) and two more repositories, in /tmp/stashwick-media
  bun scripts/media/shoot.ts       # media/*.png, one per README highlight: the real UI in headless Chromium, clicked through like a user would
  bun scripts/media/clip.ts        # media/worktree.svg: a worktree from start to finish, drawn in code from the demo repository
  ```

  Both run the app's own commands without a window through an IPC bridge (`src-tauri/src/bridge.rs`, the `screenshots` feature); `scripts/media/tauri-mock.js` stands in for the Tauri window in the browser. A failed scene leaves the page as it was in `/tmp/stashwick-media/failed.png`.

## Translations

Every text the user reads goes through `t('area.key', { param })` (`src/lib/i18n/index.ts`); the UI has no English strings of its own.

- **A new text**: add it to the right `src/lib/i18n/en/<area>.ts` (a `/** comment */` above it when the meaning isn't obvious out of context, for translators), use it with `t(...)`, or `<Rich>` when it contains `<code>`. Write whole sentences with `{placeholders}`; never glue translated pieces together, word order differs between languages. Counts are plural messages: `{ one: '{count} file', other: '{count} files' }`.
- **In Rust**: `Err(msg!("module.key", name = value))` instead of English; the text goes in `en/be.ts` under the same key. git's own output stays as it is.
- **Then translate it** in every other language folder (`zh-CN`, `ja`, `ko`, `es`, `fr`, `de`). `bun run check` fails while a language misses a key, and `bun test` checks that every language has the same placeholders and markup as English and every `msg!` key has a text.
- **A new language**: copy a language folder, translate it, add the language to `LOCALES` and `loaders` in `src/lib/i18n/index.ts` (the tests pick it up from `LOCALES`). Also add a `README.<locale>.md` and link it from the language bar of every README.

## Releasing (maintainers)

1. Set the new version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, and commit.
2. Tag and push: `git tag v0.1.0 && git push origin v0.1.0`.
3. The **Build installers** workflow (`.github/workflows/build.yml`) builds macOS, Windows and Linux installers and attaches them to a draft GitHub Release.
4. Check the draft, write the release notes, and publish it.
