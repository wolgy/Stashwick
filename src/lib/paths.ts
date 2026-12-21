// Paths as the backend gives them: absolute ones with the platform's separator (`\` on Windows,
// though git gives a worktree's main checkout with `/` there too), repo-relative ones with `/`.

/** Trailing separators, either kind. */
const TRAILING_SEPARATORS = /[\\/]+$/
const withoutTrailingSeparators = (p: string) => p.replace(TRAILING_SEPARATORS, '')
/** A path written with `\` only: a Windows one, whose joined parts get `\` too. */
const isWindowsPath = (p: string) => p.includes('\\') && !p.includes('/')

/** Folder and name of a repo-relative path. A folder entry (`sub/`, e.g. a nested repository) keeps its `/` in the name. */
export function splitPath(p: string) {
  const trimmed = p.replace(/\/+$/, '')
  const slash = trimmed === p ? '' : '/'
  const i = trimmed.lastIndexOf('/')
  return i === -1 ? { dir: '', name: trimmed + slash } : { dir: trimmed.slice(0, i), name: trimmed.slice(i + 1) + slash }
}
/** A path without trailing separators and with / as separator, for comparing. */
export const normPath = (p: string) => withoutTrailingSeparators(p).replace(/\\/g, '/')
/** Same path, ignoring trailing separators and separator style. */
export const samePath = (a: string, b: string) => normPath(a) === normPath(b)
/** `name` (a single name, or a path with /) inside `dir`, all with the separator `dir` uses. */
export const joinPath = (dir: string, name: string) =>
  withoutTrailingSeparators(dir) + (isWindowsPath(dir) ? '\\' + name.replace(/\//g, '\\') : '/' + name)
/**
 * `p` as an absolute path: a relative one is taken from `dir`, as `git -C dir` does, with `.` and
 * `..` folded so the result names the folder once (the workspace compares paths as text).
 */
export const resolvePath = (dir: string, p: string) => {
  if (/^([\\/]|[A-Za-z]:)/.test(p)) return p
  const parts: string[] = []
  for (const s of joinPath(dir, p).split(/[\\/]/)) {
    if (s === '..' && parts.length > 1) parts.pop()
    else if (s !== '.' && s !== '..') parts.push(s)
  }
  return parts.join(isWindowsPath(dir) ? '\\' : '/')
}
/** A changed file for display: `old → new` after a rename. */
export const fileLabel = (f: { path: string; origPath?: string | null }) => (f.origPath ? `${f.origPath} → ${f.path}` : f.path)

/** The last part of a path (a repository's folder name), with either separator. */
export const repoName = (p: string) => withoutTrailingSeparators(p).split(/[\\/]/).pop() || p
/** The folder `p` is in. */
export const parentDir = (p: string) => withoutTrailingSeparators(p).replace(/[\\/][^\\/]*$/, '')

/**
 * Is a linked worktree at `path` in one of the folders of `hiddenDirs` (Settings → hidden worktree
 * folders, one per line)? An entry with a separator is a path: that folder and below; a bare name
 * matches a folder of that name anywhere in `path`.
 */
export function worktreeHidden(path: string, hiddenDirs: string) {
  const norm = (p: string) => normPath(p.trim())
  const p = norm(path)
  const segs = p.split('/')
  return hiddenDirs.split('\n').some((line) => {
    const entry = norm(line)
    if (!entry) return false
    return entry.includes('/') ? p === entry || p.startsWith(entry + '/') : segs.includes(entry)
  })
}
