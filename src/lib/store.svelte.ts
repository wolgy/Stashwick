import { untrack } from 'svelte'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import {
  api,
  IpcError,
  type ErrorCode,
  type LogOrder,
  type Launch,
  type WatchFailure,
  type BranchInfo,
  type BulkResult,
  type CompareMode,
  type RebaseCommit,
  type RepoStatus,
  type RepoSummary,
  type SequencerOp,
  type Worktree,
  type AskpassPrompt,
} from './api'
import type { TrackerLink } from './links'
import { singleFlight } from './singleFlight'
import { existingRefs, setAfterSwitch } from './branchSet'
import { setLocale, t, type LocaleSetting } from './i18n'
import { copyText, isTyping, newId } from './ui'
import { samePath, repoName, worktreeHidden } from './paths'
import { pruneViewed } from './viewed'
import { mapRepos, type SectionedWorkspace } from './sections'
import { gitTooOld, gitVersionNumber, MIN_GIT } from './gitVersion'

/** A named list of repositories (main checkouts), optionally put into sections (see sections.ts). */
export interface Workspace extends SectionedWorkspace {
  id: string
  name: string
}
export interface Settings {
  gitPath: string
  editor: string
  /** look for the editors installed, for quick picks under Settings → Editor command (see editors.rs) */
  findEditors: boolean
  /** Open in Terminal's terminal: '' = the system's, a known terminal's id, or 'custom' for `terminalCommand` (see terminals.rs) */
  terminal: string
  /** the user's terminal command; the folder goes where {dir} is, else at the end */
  terminalCommand: string
  pullRebase: boolean
  /** fetch the workspace's repositories every `autoFetchMinutes` while the window has focus (see autoFetch.ts) */
  autoFetch: boolean
  autoFetchMinutes: number
  logPageSize: number
  /** the Log's commit order: newest first across branches, or each branch's commits together */
  logOrder: LogOrder
  /** the Log follows only the first parent of merge commits (`git log --first-parent`) */
  logFirstParent: boolean
  /** the Log's branch and tag labels go before the commit message instead of after it */
  logLabelsFirst: boolean
  /** one label per kind (local branches, remote branches, tags) with a count of the others */
  logCompactLabels: boolean
  /** show tags in the Log's rows (the commit details always list them) */
  logTagLabels: boolean
  /** a single click on a branch or tag in the Log's branch tree: scroll the full Log to its head,
   * filter the Log on it, or nothing (double-click checks out either way) */
  treeClick: 'jump' | 'filter' | 'none'
  theme: 'auto' | 'dark' | 'light'
  /** colour the code in diffs by its language (see highlight.ts) */
  syntaxColors: boolean
  /** diffs leave out lines that differ only in whitespace (switched in the diff viewer) */
  ignoreWhitespace: boolean
  /** show changed files as a directory tree instead of a flat list */
  groupByDir: boolean
  /**
   * Worktrees inside these folders are not listed in the sidebar; one per line.
   * A path (contains a separator) matches that folder and below; a bare name matches
   * any folder of that name in the worktree's path.
   */
  hiddenWorktreeDirs: string
  /** refresh on file system changes (see watch.rs) instead of polling every few seconds */
  watchFiles: boolean
  /** the UI's language; 'auto' = the system's */
  language: LocaleSetting
}
export interface Config {
  workspaces: Workspace[]
  activeWorkspace: string
  activeRepo: string | null
  lastRepoByWorkspace: Record<string, string>
  /** repos whose worktree rows are folded away in the sidebar */
  collapsedRepos: string[]
  /** the whole sidebar is hidden (⌘\ / Ctrl+\), for more room for the Log or Commit view */
  sidebarHidden: boolean
  /** parent folder of the last clone, offered again next time */
  cloneParent: string
  /** the base branch chosen with "Use as Base Branch…": main checkout path → remote branch
   * (`origin/develop`); a repository not in it finds its own (origin/HEAD, then main/master) */
  baseBranches: Record<string, string>
  /** the ignored files to copy into a new worktree (New Worktree → Copy ignored files): main checkout
   * path → patterns such as `.env *.local.yml`, separated by spaces or new lines */
  worktreeCopy: Record<string, string>
  /** a repository's own tracker references in commit messages (e.g. Jira's `SHOP-45`): main
   * checkout path → pattern and link (see links.ts) */
  issueLinks: Record<string, TrackerLink>
  settings: Settings
}

const defaultConfig = (): Config => ({
  workspaces: [{ id: 'default', name: 'Default', repos: [] }],
  activeWorkspace: 'default',
  activeRepo: null,
  lastRepoByWorkspace: {},
  collapsedRepos: [],
  sidebarHidden: false,
  cloneParent: '',
  baseBranches: {},
  worktreeCopy: {},
  issueLinks: {},
  settings: {
    gitPath: '',
    editor: 'zed',
    findEditors: true,
    terminal: '',
    terminalCommand: '',
    pullRebase: false,
    autoFetch: false,
    autoFetchMinutes: 10,
    logPageSize: 1000,
    logOrder: 'date',
    logFirstParent: false,
    logLabelsFirst: false,
    logCompactLabels: true,
    logTagLabels: false,
    treeClick: 'jump',
    theme: 'auto',
    syntaxColors: true,
    ignoreWhitespace: false,
    groupByDir: false,
    hiddenWorktreeDirs: '',
    watchFiles: true,
    language: 'auto',
  },
})

export interface ConsoleEntry {
  /** unique, for keying the Console's rows (new entries go on top) */
  id: number
  time: number
  title: string
  output: string
  ok: boolean
  repo: string
}
export interface Toast {
  id: number
  kind: 'info' | 'error' | 'success'
  text: string
  /** how long it stays, and its timer (stopped while the pointer is on it) */
  ms: number
  timer?: ReturnType<typeof setTimeout>
}

export type Field = {
  /** only shown while this holds for the dialog's values (e.g. for one choice of a select) */
  show?: (values: Record<string, any>) => boolean
} & (
  | { key: string; label: string; type: 'text' | 'textarea' | 'password'; value?: string; placeholder?: string }
  /** text field with a Browse… button that opens a folder picker; `name`: for a folder to be made, its
   * name in the folder picked (kept up to date with the dialog's values until the path is edited) */
  | { key: string; label: string; type: 'folder'; value?: string; placeholder?: string; name?: (values: Record<string, any>) => string }
  | { key: string; label: string; type: 'checkbox'; value?: boolean }
  | { key: string; label: string; type: 'select'; value?: string; options: { value: string; label: string }[] }
  /** a branch picked from a searchable list */
  | { key: string; label: string; type: 'ref'; value?: string; refs: RefScope }
)
/** what a branch picker lists (see RefPicker.svelte): the current repository's branches of a kind ('any':
 * also its tags and any revision; 'local' greys out those checked out in a worktree), or the ones given */
export type RefScope = 'any' | 'local' | 'remote' | { value: string; label: string }[]

export interface DialogSpec {
  title: string
  message?: string
  detail?: string
  fields?: Field[]
  ok?: string
  cancel?: string | null
  danger?: boolean
  /** a second action beside OK (e.g. Force Push next to Pull): the result then has `alt: true` */
  alt?: { label: string; danger?: boolean }
  /** for closeDialog */
  id?: string
  resolve: (v: Record<string, any> | null) => void
}

/** a file to annotate (git blame): rev null = the working tree; `line` (1-based) is scrolled into view */
export interface AnnotateTarget {
  path: string
  rev: string | null
  line?: number
}

/** the Compare tab: A ↔ B in `repo`; b null = the working tree (see openCompare) */
export interface CompareTarget {
  repo: string
  a: string
  b: string | null
  mode: CompareMode
}

/** the Interactive Rebase dialog: `commits` from `from` (inclusive) to HEAD, oldest first */
export interface RebaseTarget {
  repo: string
  from: string
  commits: RebaseCommit[]
  /** the upstream and which of `commits` are already on it (for the force-push warning) */
  upstream: string | null
  pushed: string[]
}

/** a Fetch All / Pull All in progress; `pending` = paths not finished yet, `run` = its id (newOpId) */
export interface BulkRun {
  run: number
  title: string
  done: number
  total: number
  pending: string[]
}

/** The git command of each in-progress state (RepoState.kind), e.g. for the banner and Continue / Abort. */
export const stateOp: Record<string, SequencerOp> = {
  merging: 'merge',
  rebasing: 'rebase',
  'cherry-picking': 'cherry-pick',
  reverting: 'revert',
}

export interface MenuItem {
  label: string
  action?: () => void
  danger?: boolean
  /** a promise: greyed out until it settles (e.g. a check on disk), then as it says */
  disabled?: boolean | Promise<boolean>
  shortcut?: string
  /** greyed text at the right, e.g. the value a Copy item copies */
  hint?: string
  /** a submenu's items, got each time it opens (pointed at or clicked; no `action` then) */
  submenu?: () => Promise<(MenuItem | '-')[]>
}

/** the Log's filters: the branches it shows ([] = all; also `HEAD` or a commit), a path, an author and message text ('' = any) */
export function logFilter(path = '') {
  return { branches: [] as string[], path, author: '', text: '' }
}

/**
 * The active repository's status, unproxied: it is only ever replaced, and a deep proxy would wrap
 * every file of a large working tree on each refresh. `app.status` reads and writes it (an accessor:
 * Svelte doesn't proxy those).
 */
let status = $state.raw<RepoStatus | null>(null)
/** the active repository's branches and tags, unproxied like `status` (thousands of remote branches) */
let branches = $state.raw<BranchInfo[]>([])
/** see app.statusFiles */
let statusFiles = $state.raw<string[] | null>(null)

export const app = $state({
  config: defaultConfig(),
  ready: false,
  summaries: {} as Record<string, RepoSummary>,
  /** when each sidebar summary was loaded (ms): rows other than the active one aren't watched */
  summaryAt: {} as Record<string, number>,
  get status(): RepoStatus | null {
    return status
  },
  set status(v: RepoStatus | null) {
    status = v
  },
  /**
   * The working tree files that changed since the status before `status`, as the file watcher saw
   * them; null when unknown (polling, an operation, F5, the index or HEAD changed). A view showing
   * another file can skip its reload.
   */
  get statusFiles(): string[] | null {
    return statusFiles
  },
  get branches(): BranchInfo[] {
    return branches
  },
  set branches(v: BranchInfo[]) {
    branches = v
  },
  busy: null as string | null,
  /** the id to cancel the operation `busy` shows (cancelOp); null: it can't be cancelled */
  busyCancel: null as number | null,
  /** operations (op ids, Fetch All / Pull All runs) whose Cancel was clicked and that still run */
  cancelling: [] as number[],
  toasts: [] as Toast[],
  console: [] as ConsoleEntry[],
  consoleOpen: false,
  view: 'commit' as 'commit' | 'log' | 'annotate' | 'compare' | 'overview',
  /** bumped when HEAD, a branch, a tag or the stash moved in the active repository (see bumpTokens) */
  refsToken: 0,
  /** bumped when the active repository's working tree or index changed (see bumpTokens) */
  treeToken: 0,
  dialog: null as DialogSpec | null,
  menu: null as { x: number; y: number; items: (MenuItem | '-')[] } | null,
  mergeFile: null as string | null,
  branchesOpen: false,
  settingsOpen: false,
  stashOpen: false,
  worktreesOpen: false,
  remotesOpen: false,
  logFilter: logFilter(),
  /** commit for the Log to select once loaded (Show in Log); `ref` is filtered on if it isn't loaded */
  logReveal: null as { hash: string; ref: string } | null,
  /** the Annotate tab's file; `annotateBack` holds the ones before "Annotate Previous Revision" */
  annotate: null as AnnotateTarget | null,
  annotateBack: [] as AnnotateTarget[],
  compare: null as CompareTarget | null,
  rebase: null as RebaseTarget | null,
  /** the workspace Overview tab is open */
  overview: false,
  /** the Overview shows only this section of the workspace (see sections.ts); null: all of it */
  overviewSection: null as string | null,
  bulk: null as BulkRun | null,
  /** last Fetch All / Pull All result per path that was skipped or failed (flagged on the repo row) */
  bulkNotes: {} as Record<string, BulkResult>,
})

export const repo = () => app.config.activeRepo
export const workspace = () => app.config.workspaces.find((w) => w.id === app.config.activeWorkspace) ?? app.config.workspaces[0]

// ───────── config persistence ─────────
let saveTimer: ReturnType<typeof setTimeout> | undefined
/**
 * A dialog, popup, panel or menu covers the views: a tab's own keys must not act behind it (typing
 * would go to a filter, n / p step through files the user can't see).
 */
export function overlayOpen() {
  return !!(
    app.dialog ||
    app.mergeFile ||
    app.rebase ||
    app.menu ||
    app.branchesOpen ||
    app.settingsOpen ||
    app.stashOpen ||
    app.worktreesOpen ||
    app.remotesOpen ||
    app.consoleOpen
  )
}

export function saveConfig() {
  clearTimeout(saveTimer)
  saveTimer = setTimeout(() => api.saveConfig($state.snapshot(app.config)).catch((e) => toast('error', String(e))), 300)
}

export async function initApp() {
  try {
    const c = (await api.loadConfig()) as Partial<Config> | null
    if (c && typeof c === 'object') {
      const d = defaultConfig()
      app.config = { ...d, ...c, settings: { ...d.settings, ...(c.settings ?? {}) } }
      if (!app.config.workspaces.length) app.config.workspaces = d.workspaces
      // drop fold marks of repositories no workspace lists any more (removed, or moved to another path)
      const listed = new Set(app.config.workspaces.flatMap((w) => w.repos))
      app.config.collapsedRepos = app.config.collapsedRepos.filter((r) => listed.has(r))
    }
  } catch (e) {
    toast('error', t('store.loadConfigFailed', { error: String(e) }))
  }
  await api.setGitPath(app.config.settings.gitPath)
  applyTheme()
  await setLocale(app.config.settings.language)
  // a git that can't be run shows on the first git command; this only warns about an old one
  checkGitVersion().catch(() => {})
  app.ready = true
  await refreshAll()
  listMainCheckouts()
  pruneViewed()
}

/**
 * Read the version of the git in use (Settings → Git executable); warn when it is older than
 * MIN_GIT. Throws when git can't be run.
 */
export async function checkGitVersion() {
  const msg = gitTooOldMessage(await api.gitVersion())
  if (msg) toast('error', msg, 30000)
}

/** The warning for a `git --version` output naming a git older than MIN_GIT; null when it is new enough. */
export const gitTooOldMessage = (v: string) =>
  gitTooOld(v) ? t('store.gitTooOld', { version: gitVersionNumber(v) ?? v, min: MIN_GIT }) : null

/** The workspace lists main checkouts only: replace linked worktrees added by older versions. */
function listMainCheckouts() {
  if (mapRepos(workspace(), (r) => app.summaries[r]?.main ?? r)) saveConfig()
}

export function toggleSidebar() {
  app.config.sidebarHidden = !app.config.sidebarHidden
  saveConfig()
}

export function toggleGroupByDir() {
  app.config.settings.groupByDir = !app.config.settings.groupByDir
  saveConfig()
}

/** a theme the Settings panel shows before it is saved; applyTheme uses it, also on systemLight's change */
let themePreview: Settings['theme'] | null = null
export function previewTheme(theme: Settings['theme'] | null) {
  if (theme === themePreview) return
  themePreview = theme
  applyTheme()
}

/** The system's light / dark preference, which the 'auto' theme follows (also when it changes). */
const systemLight = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: light)') : null
systemLight?.addEventListener('change', () => applyTheme())
/** Set the page's theme: 'light' or 'dark' (app.css has one palette for each), 'auto' resolved.
 *  The native window (macOS title bar) follows too, null = the system's; a forced window theme also
 *  sets prefers-color-scheme, so back on 'auto' systemLight's change event re-resolves the page. */
export function applyTheme() {
  const theme = themePreview ?? app.config.settings.theme
  document.documentElement.dataset.theme = theme === 'auto' ? (systemLight?.matches ? 'light' : 'dark') : theme
  if (isTauri())
    getCurrentWindow()
      .setTheme(theme === 'auto' ? null : theme)
      .catch(() => {})
}

// ───────── toasts / console ─────────
let toastId = 0
export function toast(kind: Toast['kind'], text: string, ms = kind === 'error' ? 9000 : 3500) {
  const id = ++toastId
  app.toasts.push({ id, kind, text, ms, timer: setTimeout(() => dismissToast(id), ms) })
}
export function dismissToast(id: number) {
  clearTimeout(app.toasts.find((toast) => toast.id === id)?.timer)
  app.toasts = app.toasts.filter((toast) => toast.id !== id)
}
/** Keep a toast while the pointer is on it (to read, select or copy its text); it gets its full time again after. */
export function holdToast(id: number, hold: boolean) {
  const held = app.toasts.find((toast) => toast.id === id)
  if (!held) return
  clearTimeout(held.timer)
  if (!hold) held.timer = setTimeout(() => dismissToast(id), held.ms)
}

// ───────── ⌘C on a selected row ─────────
/**
 * What ⌘C copies when no text is selected: the list the user last clicked (sidebar, branch tree,
 * commit list) sets it on pointerdown, a click anywhere else clears it. Handled at the window, not by
 * focus: WebKit doesn't focus a clicked button. Returns the row's name, or a function doing a copy
 * that needs more (the commit message, with its own toast).
 */
let copySource: (() => string | (() => unknown) | null | undefined) | null = null
/**
 * Set by a primary click in a list; clears the page's text selection, which a click on a button
 * leaves in place, so ⌘C copies the row and not text selected before.
 */
export function setCopySource(f: typeof copySource, e?: PointerEvent) {
  if (e && e.button !== 0) return
  copySource = f
  if (f) window.getSelection()?.removeAllRanges()
}
/** ⌘C: copy the selected row. False (let the browser copy) when typing, text is selected or no row is. */
export function copySelectedName() {
  if (isTyping(document.activeElement) || window.getSelection()?.isCollapsed === false) return false
  const src = copySource?.()
  if (!src) return false
  if (typeof src === 'function') src()
  else copyName(src)
  return true
}
/**
 * Copy a name and say so (a keyboard copy shows nothing else); `msgs` replaces the toasts' texts
 * for longer text (e.g. "Copied the commit message").
 */
export async function copyName(name: string, msgs?: { copied: string; failed: string }) {
  if (await copyText(name)) toast('info', msgs?.copied ?? t('store.copied', { name }), 1500)
  else toast('error', msgs?.failed ?? t('store.copyFailed', { name }))
}

/** Add a Console entry for any repository (not only the active one). */
let consoleId = 0
export function logConsole(title: string, output: string, ok: boolean, repoPath: string) {
  app.console.unshift({ id: ++consoleId, time: Date.now(), title, output, ok, repo: repoPath })
  if (app.console.length > 200) app.console.length = 200
}

// ───────── dialogs / menus ─────────
type DialogAnswer = Record<string, any> | null
/** dialogs asked for while another is open (a sign-in prompt arriving mid-dialog), oldest first */
const waitingDialogs: DialogSpec[] = []

/** Show a dialog; resolves with its values, or null when cancelled. One shows at a time: a dialog
 *  asked for while another is open waits for its turn. */
export function dialog(spec: Omit<DialogSpec, 'resolve'>): Promise<DialogAnswer> {
  return new Promise((resolve) => {
    waitingDialogs.push({ ...spec, resolve })
    if (!app.dialog) showNextDialog()
  })
}

/** Answer the open dialog (null: cancelled) and show the next one waiting. */
export function answerDialog(values: DialogAnswer) {
  const open = app.dialog
  if (!open) return
  showNextDialog()
  open.resolve(values)
}

/** Close dialog `id` as if cancelled: the open one, or one still waiting for its turn. */
export function closeDialog(id: string) {
  if (app.dialog?.id === id) return answerDialog(null)
  const i = waitingDialogs.findIndex((d) => d.id === id)
  if (i >= 0) waitingDialogs.splice(i, 1)[0].resolve(null)
}

function showNextDialog() {
  app.dialog = waitingDialogs.shift() ?? null
}

export async function confirm(title: string, message: string, ok = t('common.ok'), danger = false, detail?: string) {
  return (await dialog({ title, message, ok, danger, detail })) !== null
}
export async function promptText(title: string, label: string, value = '', ok = t('common.ok')) {
  const r = await dialog({ title, fields: [{ key: 'v', label, type: 'text', value }], ok })
  return r ? String(r.v ?? '').trim() : null
}
export function showMenu(e: MouseEvent, items: (MenuItem | '-')[]) {
  e.preventDefault()
  e.stopPropagation()
  // a button pressed with the keyboard: its click has no place of its own in every browser
  const at = e.type === 'click' && e.detail === 0 ? (e.currentTarget as Element | null)?.getBoundingClientRect() : null
  app.menu = { x: at?.left ?? e.clientX, y: at?.bottom ?? e.clientY, items }
  // the menu's own (reactive) items: an answer for a menu closed or replaced meanwhile changes nothing shown
  for (const it of app.menu.items) {
    if (it === '-' || !(it.disabled instanceof Promise)) continue
    const answer = it.disabled
    it.disabled = true
    answer.then(
      (d) => (it.disabled = d),
      () => {},
    )
  }
}

// ───────── diffs ─────────
/** For a component that shows a diff loaded with the `ignoreWhitespace` setting (called while it is
 *  set up): `reload` the diff when the setting is switched. */
export function onIgnoreWhitespace(reload: () => unknown) {
  $effect(() => {
    app.config.settings.ignoreWhitespace
    untrack(reload)
  })
}

// ───────── refresh ─────────
// Each runs one at a time (per repository: switching repos mid-refresh doesn't skip the new one);
// asked again meanwhile, it runs once more afterwards (see singleFlight).

/** files the watcher reported since the last status load started; null: unknown; undefined: none noted */
let watcherFiles: Set<string> | null | undefined
/** Note what changed before a status load (see app.statusFiles); null: unknown. */
function touch(files: string[] | null) {
  watcherFiles = files === null || watcherFiles === null ? null : new Set([...(watcherFiles ?? []), ...files])
}
const loadStatus = singleFlight(async (r: string) => {
  if (repo() !== r) return
  const files = watcherFiles ? [...watcherFiles] : null
  watcherFiles = undefined
  try {
    const st = await api.status(r)
    if (repo() !== r) return
    statusFiles = files
    app.status = st
    if (app.summaries[r]) fromStatus(app.summaries[r])
  } catch (e) {
    if (repo() === r) app.status = null
    toast('error', String(e))
  }
})
export async function refreshStatus() {
  const r = repo()
  if (!r) return
  touch(null)
  await loadStatus(r)
  bumpTokens(false, false)
}

/** hash of refs/stash in the active repository ('' = no stash), for the refs key */
let stash = ''
const loadBranches = singleFlight(async (r: string) => {
  if (repo() !== r) return
  try {
    const b = await api.branches(r)
    if (repo() !== r) return
    stash = b.find((x) => x.kind === 'stash')?.hash ?? ''
    app.branches = b.filter((x) => x.kind !== 'stash')
    // a branch deleted meanwhile leaves the Log's set of branches: git log fails on a name it doesn't know
    const shown = existingRefs(app.logFilter.branches, app.branches)
    if (shown.length !== app.logFilter.branches.length) app.logFilter.branches = shown
  } catch (e) {
    console.error('branches:', e)
    if (repo() === r) app.branches = []
  }
})

async function loadSummaries(paths: string[]) {
  if (!paths.length) return
  for (const x of await api.summaries(paths)) {
    fromStatus(x)
    app.summaries[x.path] = x
    app.summaryAt[x.path] = Date.now()
  }
}

/**
 * The active repository's row counts what its status found (like the Commit tab), so a file
 * change needs only the status, not a summary as well.
 */
function fromStatus(s: RepoSummary) {
  const st = app.status
  if (!st || s.path !== repo() || s.error) return
  s.changes = st.files.length
  s.changesCapped = false
  s.conflicts = st.files.filter((f) => f.conflict).length
  s.state = st.state.kind
}

let summariesAt = 0
/** refreshSummaries, unless it started less than `ms` ago. */
export function refreshStaleSummaries(ms: number) {
  return Date.now() - summariesAt < ms ? Promise.resolve() : refreshSummaries()
}

/** Every sidebar summary: the workspace's repositories, their visible worktrees and the active repository. */
export const refreshSummaries = singleFlight(async () => {
  summariesAt = Date.now()
  try {
    const paths = summaryPaths()
    await loadSummaries(paths)
    // worktrees seen for the first time
    await loadSummaries(summaryPaths().filter((p) => !paths.includes(p)))
  } catch (e) {
    console.error('summaries:', e)
  }
})

/**
 * One repository's or worktree's sidebar summary (after a change on disk), plus worktrees it lists
 * that are new. Calls within 20 ms share one backend call, which loads 4 at a time: a rescan or a
 * fetch noticed by every worktree would otherwise start a git status for each at once. Batches run
 * one after the other, so an older answer never overwrites a newer one. Resolves after the batch
 * that includes `path`.
 */
let summaryWanted = new Set<string>()
let summaryBatch: Promise<void> | null = null
let summaryChain = Promise.resolve()
function refreshSummary(path: string): Promise<void> {
  summaryWanted.add(path)
  return (summaryBatch ??= new Promise((r) => setTimeout(r, 20)).then(() => {
    summaryBatch = null
    const paths = [...summaryWanted]
    summaryWanted = new Set()
    return (summaryChain = summaryChain.then(() => loadSummaryBatch(paths)))
  }))
}

async function loadSummaryBatch(paths: string[]) {
  try {
    await loadSummaries(paths)
    const fresh = paths.flatMap((p) => visibleWorktrees(p).map((w) => w.path)).filter((p) => !app.summaries[p])
    await loadSummaries([...new Set(fresh)])
  } catch (e) {
    console.error('summary:', e)
  }
}

let lastTreeKey = ''
let lastRefsKey = ''
/**
 * After a refresh, the views reload on what changed: treeToken when the status differs or
 * with `forceReload` (files may have changed without changing it: the watcher saw a change, an operation
 * ran, F5), refsToken (with `refs`: the branches were loaded too) when HEAD or a ref moved.
 */
function bumpTokens(refs: boolean, forceReload: boolean) {
  const r = app.config.activeRepo
  const st = app.status
  const tree = `${r}\0${st?.state.kind}\0${st?.files.map((f) => `${f.index}${f.worktree}${f.path}\0${f.origPath ?? ''}`).join('\0')}`
  if (forceReload || tree !== lastTreeKey) {
    lastTreeKey = tree
    app.treeToken++
  }
  if (!refs) return
  const key = `${r}\0${st?.head ?? ''}\0${stash}\0${app.branches.map((b) => b.full + ':' + b.hash).join(',')}`
  if (key !== lastRefsKey) {
    lastRefsKey = key
    app.refsToken++
  }
}

/** Everything: the active repository and every sidebar summary. `reload`: also the working-tree views (F5). */
export async function refreshAll(reload = false) {
  const r = repo()
  touch(null)
  await Promise.all([r && loadStatus(r), r && loadBranches(r), refreshSummaries()])
  bumpTokens(true, reload)
}

/**
 * The active repository only: its status (which also updates its sidebar row) and, with `refs`
 * (HEAD, refs or config changed), its branches and summary. `forceReload`: see bumpTokens;
 * `files`: what the watcher saw change (app.statusFiles).
 */
export async function refreshActive(refs: boolean, forceReload = false, files: string[] | null = null) {
  const r = repo()
  if (!r) return
  touch(refs ? null : files)
  await Promise.all(refs ? [loadStatus(r), loadBranches(r), refreshSummary(r)] : [loadStatus(r)])
  if (repo() === r) bumpTokens(refs, forceReload)
}

/** Checkouts sharing refs with `path`: itself, its main checkout and that one's visible worktrees. */
function sharingRefs(path: string) {
  const main = app.summaries[path]?.main ?? path
  return [path, main, ...visibleWorktrees(main).map((w) => w.path)]
}

/**
 * Every checkout sharing refs with one of `paths`, once each: its sidebar row, and the views of the
 * active one. `forceReload`: see bumpTokens.
 */
async function refreshSharing(paths: string[], forceReload: boolean) {
  const a = repo()
  const isActive = (p: string) => !!a && samePath(p, a)
  const all = [...new Set(paths.flatMap(sharingRefs))]
  await Promise.all([all.some(isActive) && refreshActive(true, forceReload), ...all.filter((p) => !isActive(p)).map(refreshSummary)])
}

/**
 * After an operation or a repository switch: the active repository, `affects`, and every checkout
 * sharing refs with them (the watcher doesn't report those during our own operations, see watch.rs).
 */
function refreshAffected(affects: string[] = []) {
  const a = repo()
  return refreshSharing([...(a ? [a] : []), ...affects], true)
}

/** After a fetch in the background brought something to `path`: only refs moved, no files. */
export const refreshFetched = (path: string) => refreshSharing([path], false)

// ───────── file watching ─────────
// The backend watches only the active repository (watch.rs) and sends `repo-changed` for each
// change, debounced. Watching every checkout of a workspace cost CPU on every build or install in
// any of them and, on Linux, an inotify watch per folder of each. The other sidebar rows are
// refreshed when the app gets focus, now and then while it has it, and after our own operations;
// see startRefreshLoop. If the active repository can't be watched (inotify's limit on
// Linux), it is polled like before.

/** paths that can't be watched: polled instead */
export const polled = new Set<string>()
/** failures already noted in the Console */
const noted = new Set<string>()

export const watching = () => app.ready && app.config.settings.watchFiles

/** The sidebar rows: the workspace's repositories, their visible worktrees and the active repository. */
export function summaryPaths() {
  const ws = workspace()
  const a = app.config.activeRepo
  const wts = ws.repos.flatMap((r) => visibleWorktrees(r).map((w) => w.path))
  return [...new Set([...ws.repos, ...wts, ...(a ? [a] : [])])].sort()
}

let watchWanted: string[] = []
const sync = singleFlight(async () => {
  const paths = watchWanted
  try {
    const failed = await api.watchRepos(paths)
    polled.clear()
    watchFailed(failed)
  } catch (e) {
    polled.clear()
    watchFailed(paths.map((path) => ({ path, error: String(e) })))
  }
})
/** Make the backend watch exactly `paths` (empty = stop watching). */
export function syncWatch(paths: string[]) {
  watchWanted = paths
  return sync()
}

export function watchFailed(list: WatchFailure[]) {
  for (const { path, error } of list) {
    polled.add(path)
    if (noted.has(path)) continue
    noted.add(path)
    logConsole(t('store.notWatching', { repo: repoName(path) }), error, true, path)
  }
}

/**
 * A watched path changed on disk (`refs`: HEAD, refs or config changed). Handled right away, also
 * during an operation or a Fetch All: the backend leaves out the checkouts our own operations
 * change (they are refreshed after it), and reading never gets in their way (GIT_OPTIONAL_LOCKS=0).
 */
export function onRepoChanged(path: string, refs: boolean, files: string[] | null = null) {
  const a = app.config.activeRepo
  if (!a || !samePath(a, path)) return void refreshSummary(path)
  refreshActive(refs, true, files)
  saveIndexWhenQuiet()
  // the checkouts sharing its refs aren't watched: a commit, checkout or fetch moves their counts too
  if (refs) for (const p of sharingRefs(a)) if (!samePath(p, a)) refreshSummary(p)
}

/**
 * Let git save its index for the active repository once it has been quiet for 10 s, at most once a
 * minute: read-only calls never write it, so without this fsmonitor and the untracked cache stop
 * helping, and files touched by a build are re-read on every status (see git::save_index).
 */
let indexTimer: ReturnType<typeof setTimeout> | undefined
const savedAt: Record<string, number> = {}
export function saveIndexWhenQuiet(wait = 10_000) {
  clearTimeout(indexTimer)
  indexTimer = setTimeout(() => {
    const r = repo()
    if (!r) return
    const left = (savedAt[r] ?? 0) + 60_000 - Date.now()
    if (app.busy || left > 0) return saveIndexWhenQuiet(Math.max(left, 10_000))
    savedAt[r] = Date.now()
    // the watcher drops changes during our own operations: one made while it ran shows up after
    api
      .saveIndex(r)
      .then(() => {
        if (repo() === r) refreshStatus()
      })
      .catch((e) => console.error('save index:', e))
  }, wait)
}

/** Summaries of the paths that are polled because they can't be watched. */
export function refreshPolled() {
  return Promise.all([...polled].map(refreshSummary))
}

const STATUS_POLL_MS = 4000
const SUMMARIES_POLL_MS = 30_000
const WATCHED_SUMMARIES_MS = 90_000
/** on focus while watching, the sidebar rows loaded more recently than this are left alone */
const FOCUS_SUMMARIES_FRESH_MS = 30_000

/**
 * Refresh what the watcher doesn't report, while the window has focus (nothing runs in the
 * background but the watcher). Watching: on focus, the active repository's status (a cheap check
 * for anything the watcher missed; all of it when it is polled) and the sidebar rows not loaded in
 * the last 30 s; while focused, the polled rows every 30 s, every row every 90 s, and a polled
 * active repository's status every 4 s. Not watching: everything on focus, edited files included
 * (nothing else reports those); while focused, the active repository's status every 4 s and every
 * row every 30 s. Returns the function that stops it.
 */
export function startRefreshLoop(): () => void {
  const focusedAndIdle = () => document.hasFocus() && !app.busy
  const activePolled = () => !!app.config.activeRepo && polled.has(app.config.activeRepo)
  const onFocus = () => {
    if (!watching()) return void refreshAll(true)
    if (activePolled()) refreshActive(true, true)
    else refreshStatus()
    refreshStaleSummaries(FOCUS_SUMMARIES_FRESH_MS)
  }
  window.addEventListener('focus', onFocus)
  const timers = [
    setInterval(() => {
      if (focusedAndIdle() && (!watching() || activePolled())) refreshStatus()
    }, STATUS_POLL_MS),
    setInterval(() => {
      if (!focusedAndIdle()) return
      if (watching()) refreshPolled()
      else refreshSummaries()
    }, SUMMARIES_POLL_MS),
    setInterval(() => {
      if (focusedAndIdle() && watching()) refreshSummaries()
    }, WATCHED_SUMMARIES_MS),
  ]
  return () => {
    window.removeEventListener('focus', onFocus)
    for (const timer of timers) clearInterval(timer)
  }
}

// ───────── operations ─────────
/** The operations running, latest last: `app.busy` shows the latest, `app.busyCancel` its cancel id. */
const running: { title: string; cancel: number | null }[] = []
function setBusy(entry: (typeof running)[number], on: boolean) {
  if (on) running.push(entry)
  else running.splice(running.indexOf(entry), 1)
  app.busy = running.at(-1)?.title ?? null
  app.busyCancel = running.at(-1)?.cancel ?? null
}

let opSeq = 0
/** A new id for an operation the user can cancel (cancelOp); Fetch All / Pull All runs use one too. */
export const newOpId = () => ++opSeq

/** The status bar's Cancel: stop the running operation `id`; it ends as cancelled (op, runBulk). */
export function cancelOp(id: number) {
  if (!app.cancelling.includes(id)) app.cancelling.push(id)
  api
    .cancelOp(id)
    .then((found) => found || cancelDone(id))
    .catch((e) => console.error('cancel:', e))
}

/** `id` ended: forget its Cancel; returns whether it was clicked. */
export function cancelDone(id: number) {
  const i = app.cancelling.indexOf(id)
  if (i >= 0) app.cancelling.splice(i, 1)
  return i >= 0
}

interface OpOptions {
  /** the repository it runs in; default: the active one */
  repo?: string
  /** the toast after it succeeded */
  success?: string
  /** it doesn't need an active repository (clone, init); `fn` gets '' */
  global?: boolean
  /** checkouts it changes besides that repository (see refreshAffected) */
  affects?: string[]
  /** the status bar offers Cancel while it runs; `fn` gets the id to pass to the command (fetch, push) */
  cancellable?: boolean
}

/** How an operation ended (opOutcome): its result, or git's error text and its code (api.ts, ErrorCode). */
export type OpOutcome<T> = { ok: true; value: T } | { ok: false; err: string; code: ErrorCode | null }

/**
 * Run a git operation with busy indicator, Console entry, toast on error and refresh, and say how it
 * ended. A failure shows an error toast unless its code is in `expect`: the caller deals with those
 * itself, e.g. by offering a force variant. null: it didn't run (no repository and not
 * `global`), or it was cancelled (a Console entry, no toast).
 * The Console entry and the refresh go to the repository it started in, also when another one was
 * selected meanwhile.
 */
export async function opOutcome<T>(
  title: string,
  fn: (repo: string, cancel?: number) => Promise<T>,
  opts: OpOptions & { expect?: ErrorCode[] } = {},
): Promise<OpOutcome<T> | null> {
  const r = opts.repo ?? repo()
  if (!r && !opts.global) return null
  // a global operation (clone, init) has no repository of its own: the one it selected, if any
  const log = (output: string, ok: boolean) => logConsole(title, output, ok, r ?? repo() ?? '')
  const busy = { title, cancel: opts.cancellable ? newOpId() : null }
  setBusy(busy, true)
  try {
    const value = await fn(r ?? '', busy.cancel ?? undefined)
    // a result object may carry git's output too (CarryOutcome)
    const out = typeof value === 'string' ? value : (value as { output?: unknown } | null)?.output
    log(typeof out === 'string' ? out : '', true)
    if (opts.success) toast('success', opts.success)
    return { ok: true, value }
  } catch (e) {
    const err = String(e)
    const code = e instanceof IpcError ? e.code : null
    if (code === 'cancelled') {
      log(err, true)
      return null
    }
    log(err, false)
    if (!code || !opts.expect?.includes(code)) toast('error', t('store.opFailed', { title, error: err }))
    return { ok: false, err, code }
  } finally {
    setBusy(busy, false)
    if (busy.cancel !== null) cancelDone(busy.cancel)
    await refreshAffected([...(r ? [r] : []), ...(opts.affects ?? [])])
  }
}

/**
 * Run a git operation like opOutcome, for a caller that only needs its result: undefined when it
 * failed (with an error toast), was cancelled or didn't run.
 */
export async function op<T>(title: string, fn: (repo: string, cancel?: number) => Promise<T>, opts: OpOptions = {}) {
  const out = await opOutcome(title, fn, opts)
  return out?.ok ? out.value : undefined
}

// ───────── sign-in prompts (see src-tauri/src/askpass.rs) ─────────

/** A prompt of git's or ssh's (a password, a passphrase, an unknown host): its dialog waits for
 *  its turn like any other (see dialog). */
export function onAskpass(p: AskpassPrompt) {
  answerPrompt(p).catch((e) => toast('error', String(e)))
}

/** The prompt's helper went away unanswered (its operation was cancelled): its dialog goes too. */
export function onAskpassWithdrawn(id: number) {
  closeDialog(`askpass:${id}`)
}

async function answerPrompt(p: AskpassPrompt) {
  let answer: string | null = null
  const id = `askpass:${p.id}`
  if (p.kind === 'yes-no') {
    const r = await dialog({
      id,
      title: t('store.signInHostTitle'),
      message: t('store.signInHostMessage'),
      detail: p.prompt,
      ok: t('store.signInConnect'),
    })
    if (r) answer = 'yes'
  } else {
    const r = await dialog({
      id,
      title: t('store.signInTitle'),
      message: t('store.signInMessage'),
      detail: p.prompt,
      fields: [
        {
          key: 'v',
          label: t(p.kind === 'secret' ? 'store.signInSecret' : 'store.signInText'),
          type: p.kind === 'secret' ? 'password' : 'text',
        },
      ],
      ok: t('store.signIn'),
    })
    if (r) answer = String(r.v ?? '')
  }
  await api.askpassReply(p.id, answer)
}

// ───────── workspace / repo management ─────────
/**
 * Make `path` the active repository (null: none). What belonged to the previous one (status,
 * branches, tabs, dialogs, Log filter) is dropped, except that a Log showing the current branch goes
 * on showing the current branch. `refresh` false: the caller refreshes.
 */
export function setActiveRepo(path: string | null, refresh = true) {
  if (app.config.activeRepo === path) return
  app.config.activeRepo = path
  if (path) app.config.lastRepoByWorkspace[app.config.activeWorkspace] = path
  app.status = null
  app.branches = []
  app.logFilter = { ...logFilter(), branches: setAfterSwitch(app.logFilter.branches) }
  app.logReveal = null
  app.rebase = null
  app.mergeFile = null
  closeTab('annotate')
  closeTab('compare')
  saveConfig()
  if (refresh) refreshAffected()
  if (path) saveIndexWhenQuiet()
}

/** Close the Annotate, Compare or Overview tab, switching to Commit if it was shown. */
export function closeTab(view: 'annotate' | 'compare' | 'overview') {
  if (view === 'annotate') {
    app.annotate = null
    app.annotateBack = []
  } else if (view === 'compare') app.compare = null
  else app.overview = false
  if (app.view === view) app.view = 'commit'
}

/**
 * Open the Compare tab for A ↔ B in repository (or worktree) `r`, switching to it first if needed.
 * b null = the working tree. mode 'merge-base' (default): what B adds since it forked from A, for
 * reviewing a branch (e.g. a worktree's branch against its base); 'direct': the two trees.
 * The tab calls api.compareCommits / compareFiles with these arguments, and compareFileDiff with
 * the sides compareFiles resolved.
 */
export async function openCompare(r: string, a: string, b: string | null, mode: CompareMode = 'merge-base') {
  let cur = repo()
  if (!cur || !samePath(r, cur)) {
    try {
      r = await api.openRepo(r)
    } catch (e) {
      return toast('error', String(e))
    }
    if (!cur || !samePath(r, cur)) await openWorktree(r)
    cur = repo()
    if (!cur || !samePath(r, cur)) return
  }
  app.compare = { repo: cur, a, b, mode }
  app.view = 'compare'
}

export function selectWorkspace(id: string) {
  app.config.activeWorkspace = id
  // a section Overview belongs to the workspace it was opened in
  app.overviewSection = null
  const ws = workspace()
  const last = app.config.lastRepoByWorkspace[id]
  const main = last && app.summaries[last]?.main
  setActiveRepo(
    last && (ws.repos.includes(last) || (main && ws.repos.some((r) => samePath(r, main)))) ? last : (ws.repos[0] ?? null),
    false,
  )
  saveConfig()
  refreshAll().then(listMainCheckouts)
}

export async function addRepoPaths(paths: string[], quiet = false) {
  const ws = workspace()
  const added: string[] = []
  let first: string | null = null
  for (const p of paths) {
    try {
      let top = await api.openRepo(p)
      // a linked worktree is listed through its main checkout
      const [s] = await api.summaries([top])
      if (s?.main) top = s.main
      if (!ws.repos.includes(top)) {
        ws.repos.push(top)
        added.push(top)
      }
      first ??= top
    } catch (e) {
      toast('error', String(e))
    }
  }
  saveConfig()
  const n = added.length
  if (n && !quiet) toast('success', t('store.reposAdded', { count: n, workspace: ws.name }))
  await Promise.all(added.map(refreshSummary))
  if (!app.config.activeRepo) setActiveRepo(first)
}

export function removeRepo(path: string) {
  const ws = workspace()
  const wasActive = listedRepo(app.config.activeRepo) === path
  mapRepos(ws, (r) => (r === path ? null : r))
  if (wasActive) setActiveRepo(ws.repos[0] ?? null)
  saveConfig()
}

/**
 * Linked worktrees of a listed repo as the sidebar shows them: not in a hidden folder (the
 * active one always is), and not one whose folder is gone (git calls it prunable; only the
 * Worktrees list shows those, to prune them).
 */
export function visibleWorktrees(r: string): Worktree[] {
  const a = app.config.activeRepo
  return (app.summaries[r]?.worktrees ?? []).filter(
    (w) => w.prunable === null && ((a && samePath(a, w.path)) || !worktreeHidden(w.path, app.config.settings.hiddenWorktreeDirs)),
  )
}

/**
 * Make a worktree (or any repo path) active. Linked worktrees are not added to the
 * workspace list; the sidebar shows them under their main checkout.
 */
export async function openWorktree(path: string) {
  let top = path
  try {
    top = await api.openRepo(path)
  } catch (e) {
    return toast('error', String(e))
  }
  const existing = workspace().repos.find((r) => samePath(r, top))
  setActiveRepo(existing ?? top)
}

/**
 * Open the repositories asked for on the command line (`stashwick .`, see cli.rs): a repository
 * in another workspace switches to it, one in none is added to the active workspace; a linked
 * worktree is opened like openWorktree, listed under its main checkout.
 */
export async function openLaunches() {
  if (!app.ready) return // initApp takes them once the config is loaded
  let list: Launch[]
  try {
    list = await api.takeLaunches()
  } catch (e) {
    return toast('error', String(e))
  }
  for (const l of list) {
    if (!l.path) {
      toast('error', l.error ?? t('store.openRepoFailed'))
      continue
    }
    const listed = l.main ?? l.path
    const has = (w: Workspace) => w.repos.some((r) => samePath(r, listed))
    if (!has(workspace())) {
      const other = app.config.workspaces.find(has)
      if (other) selectWorkspace(other.id)
      else {
        const ws = workspace()
        ws.repos.push(listed)
        saveConfig()
        toast('success', t('store.repoAdded', { repo: repoName(listed), workspace: ws.name }))
      }
    }
    if (app.view === 'overview') app.view = 'commit'
    setActiveRepo(workspace().repos.find((r) => samePath(r, l.path!)) ?? l.path)
  }
}

/** The workspace entry (main checkout) a path belongs to: itself, or the main of a linked worktree. */
export function listedRepo(path: string | null) {
  if (!path) return null
  const ws = workspace()
  const hit = ws.repos.find((r) => samePath(r, path))
  if (hit) return hit
  const main = app.summaries[path]?.main
  return (main && ws.repos.find((r) => samePath(r, main))) || null
}

/** Drop a path from every workspace (used after a worktree was deleted on disk). */
export function forgetRepoPath(path: string, fallback: string | null) {
  pruneViewed(path)
  for (const w of app.config.workspaces) mapRepos(w, (r) => (samePath(r, path) ? null : r))
  if (app.config.activeRepo && samePath(app.config.activeRepo, path)) {
    const ws = workspace()
    setActiveRepo((fallback && ws.repos.find((r) => samePath(r, fallback))) || ws.repos[0] || null)
  }
  saveConfig()
}

export function newWorkspace(name: string) {
  const id = newId()
  app.config.workspaces.push({ id, name, repos: [] })
  selectWorkspace(id)
}

/** Open in Terminal: the terminal set in Settings, in folder `dir` */
export async function openInTerminal(dir: string) {
  const { terminal, terminalCommand } = app.config.settings
  try {
    await api.openInTerminal(terminal, terminalCommand, dir)
  } catch (e) {
    toast('error', String(e))
  }
}

/** `paths` are relative to `root` (the repository) */
export async function openInEditor(paths: string[], root = repo()) {
  if (!root) return
  try {
    await api.openInEditor(app.config.settings.editor, paths, root)
  } catch (e) {
    toast('error', String(e))
  }
}
