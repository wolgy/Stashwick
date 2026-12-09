import { api, type Launch, type WatchFailure, type BranchInfo, type BulkResult, type CompareMode, type RebaseCommit, type RepoStatus, type RepoSummary, type Worktree } from './api'

export interface Workspace {
  id: string
  name: string
  repos: string[]
}
export interface Settings {
  gitPath: string
  editor: string
  pullRebase: boolean
  logPageSize: number
  theme: 'auto' | 'dark' | 'light'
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
}
export interface Config {
  workspaces: Workspace[]
  activeWorkspace: string
  activeRepo: string | null
  lastRepoByWorkspace: Record<string, string>
  /** repos whose worktree rows are folded away in the sidebar */
  collapsedRepos: string[]
  /** parent folder of the last clone, offered again next time */
  cloneParent: string
  settings: Settings
}

const defaultConfig = (): Config => ({
  workspaces: [{ id: 'default', name: 'Default', repos: [] }],
  activeWorkspace: 'default',
  activeRepo: null,
  lastRepoByWorkspace: {},
  collapsedRepos: [],
  cloneParent: '',
  settings: { gitPath: '', editor: 'zed', pullRebase: false, logPageSize: 1000, theme: 'auto', groupByDir: false, hiddenWorktreeDirs: '', watchFiles: true },
})

export interface ConsoleEntry {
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
}

export type Field =
  | { key: string; label: string; type: 'text' | 'textarea'; value?: string; placeholder?: string }
  /** text field with a Browse… button that opens a folder picker */
  | { key: string; label: string; type: 'folder'; value?: string; placeholder?: string }
  | { key: string; label: string; type: 'checkbox'; value?: boolean }
  | { key: string; label: string; type: 'select'; value?: string; options: { value: string; label: string }[] }

export interface DialogSpec {
  title: string
  message?: string
  detail?: string
  fields?: Field[]
  ok?: string
  cancel?: string | null
  danger?: boolean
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

/** a Fetch All / Pull All in progress; `pending` = paths not finished yet */
export interface BulkRun {
  title: string
  done: number
  total: number
  pending: string[]
}

export interface MenuItem {
  label: string
  action?: () => void
  danger?: boolean
  disabled?: boolean
  shortcut?: string
}

export const app = $state({
  config: defaultConfig(),
  ready: false,
  summaries: {} as Record<string, RepoSummary>,
  status: null as RepoStatus | null,
  branches: [] as BranchInfo[],
  busy: null as string | null,
  toasts: [] as Toast[],
  console: [] as ConsoleEntry[],
  consoleOpen: false,
  view: 'commit' as 'commit' | 'log' | 'annotate' | 'compare' | 'overview',
  /** bump to make the log reload */
  /** bumped after every refresh (stash list, worktrees…) */
  logToken: 0,
  /** bumped only when HEAD or a ref moved — drives the (expensive) log reload */
  refsToken: 0,
  dialog: null as DialogSpec | null,
  menu: null as { x: number; y: number; items: (MenuItem | '-')[] } | null,
  mergeFile: null as string | null,
  branchesOpen: false,
  settingsOpen: false,
  stashOpen: false,
  worktreesOpen: false,
  remotesOpen: false,
  logFilter: { branch: null as string | null, path: '' as string },
  /** commit for the Log to select once loaded (Show in Log); `ref` is filtered on if it isn't loaded */
  logReveal: null as { hash: string; ref: string } | null,
  /** the Annotate tab's file; `annotateBack` holds the ones before "Annotate Previous Revision" */
  annotate: null as AnnotateTarget | null,
  annotateBack: [] as AnnotateTarget[],
  compare: null as CompareTarget | null,
  rebase: null as RebaseTarget | null,
  /** the workspace Overview tab is open */
  overview: false,
  bulk: null as BulkRun | null,
  /** last Fetch All / Pull All result per path that was skipped or failed (flagged on the repo row) */
  bulkNotes: {} as Record<string, BulkResult>,
})

export const repo = () => app.config.activeRepo
export const workspace = () => app.config.workspaces.find((w) => w.id === app.config.activeWorkspace) ?? app.config.workspaces[0]
export const repoName = (p: string) => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || p

// ───────── config persistence ─────────
let saveTimer: ReturnType<typeof setTimeout> | undefined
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
    }
  } catch (e) {
    toast('error', `Could not load config: ${e}`)
  }
  await api.setGitPath(app.config.settings.gitPath)
  applyTheme()
  app.ready = true
  await refreshAll()
  pruneViewed()
}

export function applyTheme() {
  document.documentElement.dataset.theme = app.config.settings.theme
}

// ───────── toasts / console ─────────
let toastId = 0
export function toast(kind: Toast['kind'], text: string, ms = kind === 'error' ? 9000 : 3500) {
  const id = ++toastId
  app.toasts.push({ id, kind, text })
  setTimeout(() => (app.toasts = app.toasts.filter((t) => t.id !== id)), ms)
}

function log(title: string, output: string, ok: boolean) {
  logConsole(title, output, ok, repo() ?? '')
}
/** Add a Console entry for any repository (not only the active one). */
export function logConsole(title: string, output: string, ok: boolean, repoPath: string) {
  app.console.unshift({ time: Date.now(), title, output, ok, repo: repoPath })
  if (app.console.length > 200) app.console.length = 200
}

// ───────── dialogs / menus ─────────
export function dialog(spec: Omit<DialogSpec, 'resolve'>): Promise<Record<string, any> | null> {
  return new Promise((resolve) => {
    app.dialog = { ...spec, resolve }
  })
}
export async function confirm(title: string, message: string, ok = 'OK', danger = false, detail?: string) {
  return (await dialog({ title, message, ok, danger, detail })) !== null
}
export async function promptText(title: string, label: string, value = '', ok = 'OK') {
  const r = await dialog({ title, fields: [{ key: 'v', label, type: 'text', value }], ok })
  return r ? String(r.v ?? '').trim() : null
}
export function showMenu(e: MouseEvent, items: (MenuItem | '-')[]) {
  e.preventDefault()
  e.stopPropagation()
  app.menu = { x: e.clientX, y: e.clientY, items }
}

// ───────── refresh ─────────
// per repo, so switching repos mid-refresh doesn't skip the new repo's status; a request while
// one runs (a change it may have missed) runs it once more afterwards
const refreshing = new Map<string, boolean>()
export async function refreshStatus() {
  const r = repo()
  if (!r) return
  if (refreshing.has(r)) {
    refreshing.set(r, true)
    return
  }
  refreshing.set(r, false)
  try {
    const st = await api.status(r)
    if (repo() === r) app.status = st
  } catch (e) {
    if (repo() === r) app.status = null
    toast('error', String(e))
  } finally {
    const again = refreshing.get(r)
    refreshing.delete(r)
    if (again && repo() === r) refreshStatus()
  }
}

async function refreshBranches() {
  const r = repo()
  if (!r) return
  try {
    const b = await api.branches(r)
    if (repo() === r) app.branches = b
  } catch (e) {
    console.error('branches:', e)
    if (repo() === r) app.branches = []
  }
}

let summariesBusy = false
export async function refreshSummaries() {
  const ws = workspace()
  if (!ws?.repos.length || summariesBusy) return
  summariesBusy = true
  try {
    // main checkouts, their (already known) linked worktrees and the active repo
    const live = (r: string) =>
      (app.summaries[r]?.worktrees ?? []).filter((w) => w.prunable === null && !worktreeHidden(w.path)).map((w) => w.path)
    const want = () => [...new Set([...ws.repos, ...ws.repos.flatMap(live), ...(app.config.activeRepo ? [app.config.activeRepo] : [])])]
    const paths = want()
    for (const x of await api.summaries(paths)) app.summaries[x.path] = x
    // worktrees seen for the first time
    const fresh = want().filter((p) => !paths.includes(p))
    if (fresh.length) for (const x of await api.summaries(fresh)) app.summaries[x.path] = x
    // the list holds main checkouts only: replace linked worktrees added by older versions
    const fixed: string[] = []
    for (const r of ws.repos) {
      const main = app.summaries[r]?.main ?? r
      if (!fixed.some((f) => samePath(f, main))) fixed.push(main)
    }
    if (fixed.length !== ws.repos.length || fixed.some((f, i) => f !== ws.repos[i])) {
      ws.repos = fixed
      saveConfig()
    }
  } catch (e) {
    console.error('summaries:', e)
  } finally {
    summariesBusy = false
  }
}

/** One repository's or worktree's sidebar summary (after a change on disk), plus worktrees it lists that are new. */
const summaryBusy = new Map<string, boolean>()
export async function refreshSummary(path: string) {
  if (summaryBusy.has(path)) {
    summaryBusy.set(path, true)
    return
  }
  summaryBusy.set(path, false)
  try {
    const [s] = await api.summaries([path])
    if (!s) return
    app.summaries[path] = s
    const fresh = s.worktrees.filter((w) => w.prunable === null && !worktreeHidden(w.path) && !app.summaries[w.path]).map((w) => w.path)
    if (fresh.length) for (const x of await api.summaries(fresh)) app.summaries[x.path] = x
  } catch (e) {
    console.error('summary:', e)
  } finally {
    const again = summaryBusy.get(path)
    summaryBusy.delete(path)
    if (again) refreshSummary(path)
  }
}

let lastRefsKey = ''
/** after a refresh: the log, Compare and Annotate reload when HEAD or a branch moved */
function bumpTokens() {
  app.logToken++
  const key = `${app.config.activeRepo}\0${app.status?.head ?? ''}\0${app.branches.map((b) => b.full + ':' + b.hash).join(',')}`
  if (key !== lastRefsKey) {
    lastRefsKey = key
    app.refsToken++
  }
}

export async function refreshAll() {
  await Promise.all([refreshStatus(), refreshBranches(), refreshSummaries()])
  bumpTokens()
}

/**
 * The active repository only: its status and summary and, with `refs` (HEAD or refs moved, or
 * the window got focus), its branches and the views that follow them.
 */
export async function refreshActive(refs: boolean) {
  const r = repo()
  if (!r) return
  if (!refs) {
    await Promise.all([refreshStatus(), refreshSummary(r)])
    return
  }
  await Promise.all([refreshStatus(), refreshBranches(), refreshSummary(r)])
  bumpTokens()
}

// ───────── file watching ─────────
// The backend watches every repository and visible worktree of the workspace (watch.rs) and sends
// `repo-changed` for each change, debounced. Repositories it can't watch (inotify's limit on Linux)
// are polled like before; see App.svelte for the timers.

/** paths that can't be watched: polled instead */
export const polled = new Set<string>()
/** failures already noted in the Console */
const noted = new Set<string>()
/** changes that came in during an operation: handled once it is done */
const pending = new Map<string, boolean>()

export const watching = () => app.ready && app.config.settings.watchFiles

/** What to watch: the workspace's repositories, their visible worktrees and the active repository. */
export function watchPaths() {
  const ws = workspace()
  const a = app.config.activeRepo
  const wts = ws.repos.flatMap((r) => visibleWorktrees(r, true).map((w) => w.path))
  return [...new Set([...ws.repos, ...wts, ...(a ? [a] : [])])].sort()
}

let syncing = false
let nextSync: string[] | null = null
/** Make the backend watch exactly `paths` (empty = stop watching). */
export async function syncWatch(paths: string[]) {
  if (syncing) {
    nextSync = paths
    return
  }
  syncing = true
  try {
    const failed = await api.watchRepos(paths)
    polled.clear()
    watchFailed(failed)
  } catch (e) {
    polled.clear()
    watchFailed(paths.map((path) => ({ path, error: String(e) })))
  } finally {
    syncing = false
    const n = nextSync
    nextSync = null
    if (n) syncWatch(n)
  }
}

export function watchFailed(list: WatchFailure[]) {
  for (const { path, error } of list) {
    polled.add(path)
    if (noted.has(path)) continue
    noted.add(path)
    logConsole(`Not watching ${repoName(path)} for changes; checking it every few seconds instead`, error, true, path)
  }
}

/** A watched path changed on disk (`refs`: HEAD or refs moved). */
export function onRepoChanged(path: string, refs: boolean) {
  if (app.busy || app.bulk) {
    pending.set(path, (pending.get(path) ?? false) || refs)
    return
  }
  const a = app.config.activeRepo
  if (a && samePath(a, path)) refreshActive(refs)
  else refreshSummary(path)
}

/** After an operation: the changes that came in meanwhile, once per path. */
export function flushChanges() {
  if (app.busy || app.bulk || !pending.size) return
  const list = [...pending]
  pending.clear()
  for (const [p, refs] of list) onRepoChanged(p, refs)
}

/** Summaries of the paths that are polled because they can't be watched. */
export async function refreshPolled() {
  const paths = [...polled].filter((p) => !summaryBusy.has(p))
  if (!paths.length) return
  try {
    for (const x of await api.summaries(paths)) app.summaries[x.path] = x
  } catch (e) {
    console.error('summaries:', e)
  }
}

// ───────── operations ─────────
/** Run a git operation with busy indicator, console log, toast on error and refresh. */
/**
 * `handled`: called with the error text; return true when the caller deals with
 * this specific failure itself (no error toast), e.g. to offer a force variant.
 * `global`: the operation doesn't need an active repository (clone, init); `fn` gets ''.
 */
export async function op<T>(
  title: string,
  fn: (repo: string) => Promise<T>,
  opts: { success?: string; quiet?: boolean; handled?: (err: string) => boolean; global?: boolean } = {},
) {
  const r = repo()
  if (!r && !opts.global) return undefined
  app.busy = title
  try {
    const res = await fn(r ?? '')
    log(title, typeof res === 'string' ? res : '', true)
    if (opts.success) toast('success', opts.success)
    return res
  } catch (e) {
    const msg = String(e)
    log(title, msg, false)
    if (!opts.handled?.(msg)) toast('error', `${title} failed:\n${msg}`)
    return undefined
  } finally {
    app.busy = null
    await refreshAll()
  }
}

// ───────── workspace / repo management ─────────
export function selectRepo(path: string) {
  if (app.config.activeRepo === path) return
  app.config.activeRepo = path
  app.config.lastRepoByWorkspace[app.config.activeWorkspace] = path
  app.status = null
  app.branches = []
  app.logFilter = { branch: null, path: '' }
  app.logReveal = null
  app.rebase = null
  closeAnnotate()
  closeCompare()
  saveConfig()
  refreshAll()
}

/** Drop the Annotate tab (it belongs to the previous repository, or was closed). */
export function closeAnnotate() {
  app.annotate = null
  app.annotateBack = []
  if (app.view === 'annotate') app.view = 'commit'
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

// ───────── review: files marked as viewed in the Compare tab ─────────
// Kept in localStorage (this machine's UI state, like panel sizes) rather than config.json: it
// changes on every click, can grow to thousands of paths, and losing it only means ticking boxes
// again. One entry per comparison (repository or worktree path, A as typed, B; '' = working tree)
// mapping each viewed file to the fingerprint of its change when it was marked: a file whose change
// is different now (edited again since) no longer counts as viewed.
const VIEWED_KEY = 'stashwick.viewed'
/** entries kept (most recently used first) and how long an unused one is kept */
const VIEWED_MAX = 300
const VIEWED_DAYS = 90
type ViewedStore = Record<string, { t: number; repo: string; files: Record<string, string> }>

function readViewed(): ViewedStore {
  try {
    const v = JSON.parse(localStorage.getItem(VIEWED_KEY) ?? '{}')
    return v && typeof v === 'object' ? v : {}
  } catch {
    return {}
  }
}
function writeViewed(s: ViewedStore) {
  try {
    localStorage.setItem(VIEWED_KEY, JSON.stringify(s))
  } catch {
    /* storage full or unavailable */
  }
}
const normPath = (p: string) => p.replace(/[\\/]+$/, '').replace(/\\/g, '/')
export const viewedKey = (repoPath: string, a: string, b: string | null) => JSON.stringify([normPath(repoPath), a, b ?? ''])

/** Files marked as viewed in a comparison: path → fingerprint of its change when marked. */
export function loadViewed(key: string): Record<string, string> {
  return readViewed()[key]?.files ?? {}
}
export function saveViewed(key: string, repoPath: string, files: Record<string, string>) {
  const s = readViewed()
  if (Object.keys(files).length) s[key] = { t: Date.now(), repo: normPath(repoPath), files }
  else delete s[key]
  const keys = Object.keys(s)
  if (keys.length > VIEWED_MAX) for (const k of keys.sort((x, y) => s[y].t - s[x].t).slice(VIEWED_MAX)) delete s[k]
  writeViewed(s)
}
/**
 * Forget the viewed marks of `gone` (a removed worktree), or of every repository or worktree
 * folder that no longer exists; also drops comparisons not opened for 90 days.
 */
export async function pruneViewed(gone?: string) {
  const repos = [...new Set(Object.values(readViewed()).map((e) => e.repo))]
  let dead: Set<string>
  if (gone) dead = new Set([normPath(gone)])
  else {
    try {
      const alive = new Set((await api.existingDirs(repos)).map(normPath))
      dead = new Set(repos.filter((r) => !alive.has(r)))
    } catch {
      return
    }
  }
  // read again: marks may have changed meanwhile
  const s = readViewed()
  const old = Date.now() - VIEWED_DAYS * 864e5
  let changed = false
  for (const [k, e] of Object.entries(s)) {
    if (dead.has(e.repo) || !(e.t > old)) {
      delete s[k]
      changed = true
    }
  }
  if (changed) writeViewed(s)
}

/** Close the workspace Overview tab. */
export function closeOverview() {
  app.overview = false
  if (app.view === 'overview') app.view = 'commit'
}

/** Drop the Compare tab (it belongs to the previous repository, or was closed). */
export function closeCompare() {
  app.compare = null
  if (app.view === 'compare') app.view = 'commit'
}

export function selectWorkspace(id: string) {
  app.config.activeWorkspace = id
  const ws = workspace()
  const last = app.config.lastRepoByWorkspace[id]
  const main = last && app.summaries[last]?.main
  app.config.activeRepo = last && (ws.repos.includes(last) || (main && ws.repos.some((r) => samePath(r, main)))) ? last : (ws.repos[0] ?? null)
  app.status = null
  app.branches = []
  app.rebase = null
  closeAnnotate()
  closeCompare()
  saveConfig()
  refreshAll()
}

export async function addRepoPaths(paths: string[], quiet = false) {
  const ws = workspace()
  let added = 0
  for (const p of paths) {
    try {
      let top = await api.openRepo(p)
      // a linked worktree is listed through its main checkout
      const [s] = await api.summaries([top])
      if (s?.main) top = s.main
      if (!ws.repos.includes(top)) {
        ws.repos.push(top)
        added++
      }
      if (!app.config.activeRepo) app.config.activeRepo = top
    } catch (e) {
      toast('error', String(e))
    }
  }
  saveConfig()
  if (added && !quiet) toast('success', `Added ${added} repositor${added === 1 ? 'y' : 'ies'} to ${ws.name}`)
  await refreshAll()
}

export function removeRepo(path: string) {
  const ws = workspace()
  const wasActive = listedRepo(app.config.activeRepo) === path
  ws.repos = ws.repos.filter((r) => r !== path)
  if (wasActive) app.config.activeRepo = ws.repos[0] ?? null
  saveConfig()
  refreshAll()
}

/** Is a linked worktree excluded from the sidebar by the "hidden worktree folders" setting? */
export function worktreeHidden(path: string) {
  const norm = (p: string) => p.trim().replace(/\\/g, '/').replace(/\/+$/, '')
  const p = norm(path)
  const segs = p.split('/')
  return app.config.settings.hiddenWorktreeDirs.split('\n').some((raw) => {
    const e = norm(raw)
    if (!e) return false
    return e.includes('/') ? p === e || p.startsWith(e + '/') : segs.includes(e)
  })
}

/**
 * Linked worktrees of a listed repo as the sidebar shows them: not in a hidden folder
 * (the active one always is). `existing`: leave out worktrees whose folder is missing.
 */
export function visibleWorktrees(r: string, existing = false): Worktree[] {
  const a = app.config.activeRepo
  return (app.summaries[r]?.worktrees ?? []).filter(
    (w) => ((a && samePath(a, w.path)) || !worktreeHidden(w.path)) && (!existing || w.prunable === null),
  )
}

/** Same path, ignoring trailing separators and separator style. */
export const samePath = (a: string, b: string) => {
  const n = (p: string) => p.replace(/[\\/]+$/, '').replace(/\\/g, '/')
  return n(a) === n(b)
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
  selectRepo(existing ?? top)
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
      toast('error', l.error ?? 'Could not open the repository')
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
        toast('success', `Added ${repoName(listed)} to ${ws.name}`)
      }
    }
    if (app.view === 'overview') app.view = 'commit'
    selectRepo(workspace().repos.find((r) => samePath(r, l.path!)) ?? l.path)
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
  for (const w of app.config.workspaces) w.repos = w.repos.filter((r) => !samePath(r, path))
  if (app.config.activeRepo && samePath(app.config.activeRepo, path)) {
    const ws = workspace()
    app.config.activeRepo = null
    const next = fallback && ws.repos.find((r) => samePath(r, fallback))
    if (next) selectRepo(next)
    else if (ws.repos[0]) selectRepo(ws.repos[0])
  }
  saveConfig()
}

export function newWorkspace(name: string) {
  const id = Math.random().toString(36).slice(2, 10)
  app.config.workspaces.push({ id, name, repos: [] })
  selectWorkspace(id)
}

export async function openInEditor(paths: string[]) {
  const r = repo()
  if (!r) return
  try {
    await api.openInEditor(app.config.settings.editor, paths, r)
  } catch (e) {
    toast('error', String(e))
  }
}

// ───────── formatting ─────────
export function fmtDate(unix: number) {
  const d = new Date(unix * 1000)
  const now = new Date()
  const time = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString()
  if (sameDay(d, now)) return `Today ${time}`
  const y = new Date(now)
  y.setDate(now.getDate() - 1)
  if (sameDay(d, y)) return `Yesterday ${time}`
  return d.toLocaleDateString([], { year: 'numeric', month: 'short', day: 'numeric' }) + ' ' + time
}
export const short = (h: string) => h.slice(0, 8)
/** A compare side for display: the ref name, a short hash, or "Working tree" (null). */
export const revLabel = (rev: string | null) => (rev === null ? 'Working tree' : /^[0-9a-f]{40}$/i.test(rev) ? short(rev) : rev)
const isMac = navigator.platform.toLowerCase().includes('mac')
export const mod = (e: KeyboardEvent | MouseEvent) => (isMac ? e.metaKey : e.ctrlKey)
export const modLabel = isMac ? '⌘' : 'Ctrl+'
