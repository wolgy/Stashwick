import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import type { BranchInfo } from './api'
import { formatLocale, t } from './i18n'
import { stateText } from './stateLabels'

/** A short random id (workspaces, sections). */
export const newId = () => Math.random().toString(36).slice(2, 10)

type SplitterParams = { onStart: () => void; onDelta: (dx: number, dy: number) => void; onRoom?: (box: HTMLElement) => void }
/** Svelte action: drag a splitter. Calls onDelta with pixel movement since drag start, and onRoom with
 * the element the splitter is in, now and when that changes size. */
export function splitter(node: HTMLElement, params: SplitterParams) {
  let p = params
  const box = node.parentElement!
  const room = p.onRoom && new ResizeObserver(() => p.onRoom?.(box))
  room?.observe(box)
  p.onRoom?.(box)
  const down = (e: PointerEvent) => {
    e.preventDefault()
    const sx = e.clientX
    const sy = e.clientY
    p.onStart()
    const move = (ev: PointerEvent) => p.onDelta(ev.clientX - sx, ev.clientY - sy)
    const up = () => {
      window.removeEventListener('pointermove', move)
      window.removeEventListener('pointerup', up)
      document.body.style.cursor = ''
    }
    document.body.style.cursor = getComputedStyle(node).cursor
    window.addEventListener('pointermove', move)
    window.addEventListener('pointerup', up)
  }
  node.addEventListener('pointerdown', down)
  return {
    update(np: SplitterParams) {
      p = np
      p.onRoom?.(box)
    },
    destroy() {
      room?.disconnect()
      node.removeEventListener('pointerdown', down)
    },
  }
}

/** A value kept in localStorage as `stashwick.<key>`; `initial` when there is none or storage is unavailable. */
export function persisted<T>(key: string, initial: T, parse: (s: string) => T, show: (v: T) => string = String) {
  const k = `stashwick.${key}`
  let v = initial
  try {
    const s = localStorage.getItem(k)
    if (s !== null) v = parse(s)
  } catch {
    /* storage unavailable */
  }
  return {
    get: () => v,
    set: (n: T) => {
      v = n
      try {
        localStorage.setItem(k, show(n))
      } catch {
        /* ignore */
      }
    },
  }
}

/** Persisted panel size. */
export const sizeStore = (key: string, initial: number) => persisted(`size.${key}`, initial, (s) => Number(s) || initial)
/** Persisted on/off setting ('1' / '0'). */
export const flagStore = (key: string, initial: boolean) =>
  persisted(
    key,
    initial,
    (s) => (s === '0' || s === '1' ? s === '1' : initial),
    (b) => (b ? '1' : '0'),
  )

/**
 * Copy to the clipboard; false when it failed. Rust writes it: WebKit (macOS) lets the page write the
 * clipboard only during the click, so a copy that first awaits an IPC call (e.g. the commit message) failed.
 */
export async function copyText(text: string) {
  try {
    await writeText(text)
    return true
  } catch {
    return false
  }
}

/** Fuzzy-ish match for pickers: every character of `q` appears in `s` in order (case-insensitive). */
export function fuzzyMatch(q: string, s: string) {
  if (!q) return true
  const hay = s.toLowerCase()
  let i = 0
  for (const ch of q.toLowerCase()) {
    i = hay.indexOf(ch, i)
    if (i === -1) return false
    i++
  }
  return true
}

/**
 * Local branches (current first, then newest), remote branches and tags of `branches` matching `q`,
 * for the pickers: 40 of each, 200 when searching.
 */
export function filterRefs(branches: BranchInfo[], q: string) {
  const lim = q ? 200 : 40
  const match = (b: { name: string }) => fuzzyMatch(q, b.name)
  return {
    locals: branches.filter((b) => b.kind === 'local' && match(b)).sort((a, b) => Number(b.current) - Number(a.current) || b.time - a.time),
    remotes: branches.filter((b) => b.kind === 'remote' && match(b)).slice(0, lim),
    tags: branches.filter((b) => b.kind === 'tag' && match(b)).slice(0, lim),
  }
}

/** ↑ / ↓ in a picker list: the new active index (the key is consumed), or null for any other key. */
export function listNav(e: KeyboardEvent, active: number, count: number) {
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return null
  e.preventDefault()
  return Math.max(0, Math.min(count - 1, active + (e.key === 'ArrowDown' ? 1 : -1)))
}

/** A file status letter for display: untracked ('?') shows as U. */
export const statusLetter = (s: string) => (s === '?' ? 'U' : s)
/** The suffix of a status's CSS classes (st-…, fname-…): Q for untracked. */
export const statusClass = (s: string) => (s === '?' ? 'Q' : s)

/**
 * A remote branch's remote and its name there (`origin/feature/x` → origin, feature/x). Remote
 * names may contain '/': BranchInfo.remote has the real one; without it, the first segment.
 */
export function splitRemote(b: { name: string; remote?: string | null }) {
  const remote = b.remote ?? b.name.split('/')[0]
  return { remote, branch: b.name.slice(remote.length + 1) }
}

/**
 * Local branch `name`'s own copy on a remote, when it can be deleted along with it (the Delete
 * dialogs offer it): the remote branch it tracks, if that exists, has the same name there and isn't
 * protected (a remote's main, master or default branch). A branch made from `origin/release` tracks
 * that one too, but as its base: other people's branch, never offered.
 * `branches`: the repository's branch list.
 */
export function deletableUpstream(name: string, branches: Pick<BranchInfo, 'kind' | 'name' | 'upstream' | 'remote' | 'protected'>[]) {
  const upstream = branches.find((x) => x.kind === 'local' && x.name === name)?.upstream
  const remote = upstream ? branches.find((x) => x.kind === 'remote' && x.name === upstream) : undefined
  return remote && !remote.protected && splitRemote(remote).branch === name ? remote.name : null
}

// ───────── formatting ─────────
/** A summary's branch, or null when detached (the summary then holds "(short hash)"). */
export const summaryBranch = (b: string | null | undefined) => (b && !b.startsWith('(') ? b : null)
/**
 * Can a change to the working tree files `changed` (app.statusFiles: null = unknown) have changed
 * `paths`? A file, or a folder above it, among them.
 */
export function maybeChanged(changed: string[] | null, ...paths: (string | null | undefined)[]) {
  return !changed || paths.some((p) => p && changed.some((c) => p === c || p.startsWith(c + '/')))
}

/** A sidebar summary's changed-files badge: `10000+` when the count stopped at the cap. */
export function changesLabel(s: { changes: number; changesCapped: boolean }) {
  return s.changesCapped ? `${s.changes}+` : String(s.changes)
}

export function fmtDate(unix: number) {
  const d = new Date(unix * 1000)
  const now = new Date()
  const time = d.toLocaleTimeString(formatLocale(), { hour: '2-digit', minute: '2-digit' })
  const sameDay = (a: Date, b: Date) => a.toDateString() === b.toDateString()
  if (sameDay(d, now)) return t('common.today', { time })
  const y = new Date(now)
  y.setDate(now.getDate() - 1)
  if (sameDay(d, y)) return t('common.yesterday', { time })
  return d.toLocaleDateString(formatLocale(), { year: 'numeric', month: 'short', day: 'numeric' }) + ' ' + time
}
/** A size in bytes as `950 B`, `12.3 kB`, `4.1 MB`, in the formatting locale's words and digits. */
export function fmtSize(bytes: number) {
  const units = ['byte', 'kilobyte', 'megabyte', 'gigabyte'] as const
  let i = 0
  while (bytes >= 1000 && i < units.length - 1) {
    bytes /= 1000
    i++
  }
  return bytes.toLocaleString(formatLocale(), { style: 'unit', unit: units[i], unitDisplay: 'short', maximumFractionDigits: i ? 1 : 0 })
}
export const short = (h: string) => h.slice(0, 8)
/** What a checkout has checked out: its branch, `(short hash)` when detached, `…` before it's known. */
export const headLabel = (branch: string | null | undefined, head: string | null | undefined) => branch ?? (head ? `(${short(head)})` : '…')
/** A compare side for display: the ref name, a short hash, or "Working tree" (null). */
export const revLabel = (rev: string | null) => (rev === null ? t('common.workingTree') : /^[0-9a-f]{40}$/i.test(rev) ? short(rev) : rev)
/** What is in progress in a checkout (a `StateKind`), as a small label: "merging" (see stateLabels.ts). */
export const stateLabel = (k: string) => stateText(k, 'badge')
export const isMac = (globalThis.navigator?.platform ?? '').toLowerCase().includes('mac')
export const mod = (e: KeyboardEvent | MouseEvent) => (isMac ? e.metaKey : e.ctrlKey)
export const modLabel = isMac ? '⌘' : 'Ctrl+'
/** ⌘<letter> / Ctrl+<letter> without Shift or Alt; the physical key when the layout's letter isn't Latin (e.g. Russian). */
export const isModKey = (e: KeyboardEvent, letter: string) =>
  mod(e) &&
  !e.shiftKey &&
  !e.altKey &&
  (e.key.toLowerCase() === letter || (!/^[a-z]$/i.test(e.key) && e.code === `Key${letter.toUpperCase()}`))
/** ⌘C / Ctrl+C */
export const isCopyKey = (e: KeyboardEvent) => isModKey(e, 'c')
/** Keys typed into `el` go into a field (not a checkbox), so list shortcuts should leave them alone. */
export const isTyping = (el: Element | null) =>
  el instanceof HTMLInputElement
    ? el.type !== 'checkbox'
    : el instanceof HTMLElement && (el.isContentEditable || ['TEXTAREA', 'SELECT'].includes(el.tagName))
