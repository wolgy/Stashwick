// Review: files marked as viewed in the Compare tab.
// Kept in localStorage (this machine's UI state, like panel sizes) rather than config.json: it
// changes on every click, can grow to thousands of paths, and losing it only means ticking boxes
// again. One entry per comparison (repository or worktree path, A as typed, B; '' = working tree)
// mapping each viewed file to the fingerprint of its change when it was marked: a file whose change
// is different now (edited again since) no longer counts as viewed.
import { api } from './api'
import { normPath } from './paths'

const VIEWED_KEY = 'stashwick.viewed'
/** entries kept (most recently used first) and how long an unused one is kept */
export const VIEWED_MAX = 300
export const VIEWED_DAYS = 90
const DAY_MS = 24 * 60 * 60 * 1000

/** comparison key (viewedKey) → when it was last saved (ms), its checkout, and file → fingerprint */
export type ViewedStore = Record<string, { t: number; repo: string; files: Record<string, string> }>

/** The stored marks; {} when there are none or they can't be read. */
export function parseViewed(json: string | null): ViewedStore {
  try {
    const v = JSON.parse(json ?? '{}')
    return v && typeof v === 'object' ? v : {}
  } catch {
    return {}
  }
}

function readViewed(): ViewedStore {
  try {
    return parseViewed(localStorage.getItem(VIEWED_KEY))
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
export const viewedKey = (repoPath: string, a: string, b: string | null) => JSON.stringify([normPath(repoPath), a, b ?? ''])

/** Files marked as viewed in a comparison: path → fingerprint of its change when marked. */
export function loadViewed(key: string): Record<string, string> {
  return readViewed()[key]?.files ?? {}
}
export function saveViewed(key: string, repoPath: string, files: Record<string, string>) {
  const s = readViewed()
  setViewed(s, key, repoPath, files, Date.now())
  writeViewed(s)
}

/** Put a comparison's marks into `s` (none: drop its entry), keeping the VIEWED_MAX most recently saved. */
export function setViewed(s: ViewedStore, key: string, repoPath: string, files: Record<string, string>, now: number) {
  if (Object.keys(files).length) s[key] = { t: now, repo: normPath(repoPath), files }
  else delete s[key]
  const keys = Object.keys(s)
  if (keys.length > VIEWED_MAX) for (const k of keys.sort((x, y) => s[y].t - s[x].t).slice(VIEWED_MAX)) delete s[k]
}

/**
 * Drop from `s` the entries of checkouts in `dead` and those not saved for VIEWED_DAYS; an entry
 * without a usable time (stored by hand, or damaged) goes too. Returns whether any went.
 */
export function dropStaleViewed(s: ViewedStore, dead: Set<string>, now: number) {
  const oldest = now - VIEWED_DAYS * DAY_MS
  let changed = false
  for (const [k, e] of Object.entries(s)) {
    // not `t <= oldest`: that is false for a missing or NaN time, which would keep the entry
    if (dead.has(e.repo) || !(e.t > oldest)) {
      delete s[k]
      changed = true
    }
  }
  return changed
}

/**
 * Forget the viewed marks of `gone` (a removed worktree), or of every repository or worktree
 * folder that no longer exists; also drops comparisons not opened for VIEWED_DAYS.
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
  if (dropStaleViewed(s, dead, Date.now())) writeViewed(s)
}
