// Sections: optional, foldable headings in a workspace's repository list. A workspace without any
// looks and behaves as before. `ws.repos` stays the one ordered list of the workspace (Fetch All,
// Pull All, the Overview and the file watcher read it); `sectionOf` puts a repository under a
// section, and the sidebar shows each section's repositories in their `ws.repos` order.

import { newId } from './ui'
import { samePath } from './paths'

export interface Section {
  id: string
  name: string
  /** folded in the sidebar */
  collapsed?: boolean
}

/** The part of a Workspace the sections use (see store.svelte.ts). */
export interface SectionedWorkspace {
  repos: string[]
  sections?: Section[]
  /** repository path → section id; a repository not in it (or in a section that's gone) has none */
  sectionOf?: Record<string, string>
}

/** Section `id` of the workspace; undefined when it has none of that id (deleted, another workspace's, null). */
export const sectionById = (ws: SectionedWorkspace, id: string | null | undefined) =>
  id ? ws.sections?.find((s) => s.id === id) : undefined

/** The section `path` is in, or null. */
export function sectionIdOf(ws: SectionedWorkspace, path: string): string | null {
  return sectionById(ws, ws.sectionOf?.[path])?.id ?? null
}

export interface RepoGroup {
  /** null: the repositories in no section, listed first */
  section: Section | null
  repos: string[]
}

/** The workspace's repositories by section, in sidebar order: those in none first, then each section (also empty ones). */
export function groupRepos(ws: SectionedWorkspace): RepoGroup[] {
  const none: RepoGroup = { section: null, repos: [] }
  const byId = new Map((ws.sections ?? []).map((s) => [s.id, { section: s, repos: [] as string[] }]))
  for (const r of ws.repos) (byId.get(ws.sectionOf?.[r] ?? '') ?? none).repos.push(r)
  return [none, ...byId.values()]
}

/** The repositories `Ctrl/⌘+1…9` switch to, in order: as the sidebar shows them, folded sections left out. */
export function numberedRepos(ws: SectionedWorkspace): string[] {
  return groupRepos(ws).flatMap((g) => (g.section?.collapsed ? [] : g.repos))
}

/** The repositories of section `id` (null: those in no section), in order. */
export function reposIn(ws: SectionedWorkspace, id: string | null): string[] {
  return ws.repos.filter((r) => sectionIdOf(ws, r) === id)
}

/**
 * Put `path` in section `id` (null: none), just before `before` (a repository of that section), or
 * after the section's last repository when `before` is null. Returns whether anything changed.
 */
export function placeRepo(ws: SectionedWorkspace, path: string, id: string | null, before: string | null): boolean {
  if (!ws.repos.includes(path) || before === path) return false
  const oldId = sectionIdOf(ws, path)
  const list = ws.repos.filter((r) => r !== path)
  let at: number
  if (before !== null && list.includes(before)) at = list.indexOf(before)
  else {
    const last = list.findLastIndex((r) => sectionIdOf(ws, r) === id)
    // an empty section: where the repository already is
    at = last >= 0 ? last + 1 : ws.repos.indexOf(path)
  }
  list.splice(at, 0, path)
  const moved = list.some((r, i) => r !== ws.repos[i])
  if (moved) ws.repos = list
  if (oldId !== id) {
    const map = { ...ws.sectionOf }
    if (id === null) delete map[path]
    else map[path] = id
    ws.sectionOf = map
  }
  return moved || oldId !== id
}

/** A row of the sidebar's list: a section's header, or a repository (`sectionId`: the section it heads or is in). */
export type ListRow = { kind: 'section'; sectionId: string } | { kind: 'repo'; sectionId: string | null; path: string }

/**
 * Where a repository dragged from row `from` of the sidebar's `rows` lands when dropped in gap `to`
 * (0: before the first row): in the section of the row above the gap (a header: its section; none
 * above: no section), before the repository below the gap when that one is in the same section, else
 * at the section's end (see placeRepo). Null when it was dropped back next to itself: nothing moves,
 * where placing it anyway could change the hidden order of a folded section.
 */
export function dropTarget(rows: readonly ListRow[], from: number, to: number): { sectionId: string | null; before: string | null } | null {
  if (from < 0 || to === from || to === from + 1) return null
  // the rows around the gap, without the dragged repository itself
  const others = rows.filter((_, i) => i !== from)
  const at = to > from ? to - 1 : to
  const above = others[at - 1]
  const below = others[at]
  const sectionId = above?.sectionId ?? null
  const before = below?.kind === 'repo' && below.sectionId === sectionId ? below.path : null
  return { sectionId, before }
}

/** Put `path` at the end of section `id` (null: none), unless it is in that section already. */
export function setSection(ws: SectionedWorkspace, path: string, id: string | null): boolean {
  return sectionIdOf(ws, path) !== id && placeRepo(ws, path, id, null)
}

/** Move `path` by `d` places among the repositories of its own section (clamped). Returns whether it moved. */
export function moveInSection(ws: SectionedWorkspace, path: string, d: number): boolean {
  const id = sectionIdOf(ws, path)
  const sibs = reposIn(ws, id)
  const i = sibs.indexOf(path)
  const j = Math.max(0, Math.min(sibs.length - 1, i + d))
  if (i < 0 || j === i) return false
  return placeRepo(ws, path, id, j > i ? (sibs[j + 1] ?? null) : sibs[j])
}

/** Add a section named `name` at the end and return its id. */
export function addSection(ws: SectionedWorkspace, name: string): string {
  const id = newId()
  ws.sections = [...(ws.sections ?? []), { id, name }]
  return id
}

/** Move section `id` by `d` places (clamped). */
export function moveSection(ws: SectionedWorkspace, id: string, d: number) {
  const list = [...(ws.sections ?? [])]
  const i = list.findIndex((s) => s.id === id)
  const j = Math.max(0, Math.min(list.length - 1, i + d))
  if (i < 0 || j === i) return
  list.splice(j, 0, ...list.splice(i, 1))
  ws.sections = list
}

/** Delete section `id`: its repositories stay in the workspace, in no section. */
export function deleteSection(ws: SectionedWorkspace, id: string) {
  ws.sections = (ws.sections ?? []).filter((s) => s.id !== id)
  ws.sectionOf = Object.fromEntries(Object.entries(ws.sectionOf ?? {}).filter(([, s]) => s !== id))
  if (!ws.sections.length) {
    delete ws.sections
    delete ws.sectionOf
  }
}

/**
 * What Collapse All / Expand All would change in the sidebar: whether a section or a repository's
 * worktree rows are still open (`canFold`) or folded (`canUnfold`). `collapsed` is the config's
 * `collapsedRepos`; `hasWorktrees` says which repositories have worktree rows to fold at all.
 */
export function foldState(ws: SectionedWorkspace, collapsed: string[], hasWorktrees: (path: string) => boolean) {
  const secs = ws.sections ?? []
  const repos = ws.repos.filter(hasWorktrees)
  return {
    canFold: secs.some((s) => !s.collapsed) || repos.some((r) => !collapsed.includes(r)),
    canUnfold: secs.some((s) => s.collapsed) || repos.some((r) => collapsed.includes(r)),
  }
}

/**
 * Collapse All (`fold`) / Expand All: fold or unfold every section of the workspace and every one of
 * its repositories' worktree rows. Returns the new `collapsedRepos`; other workspaces' entries stay.
 * Every repository is folded, also those without worktrees yet, so one added later starts folded too.
 */
export function setAllFolded(ws: SectionedWorkspace, collapsed: string[], fold: boolean): string[] {
  for (const s of ws.sections ?? []) s.collapsed = fold
  const rest = collapsed.filter((r) => !ws.repos.includes(r))
  return fold ? [...rest, ...ws.repos] : rest
}

/**
 * Rewrite the workspace's repository paths: `f` gives each one's new path, or null to drop it; a path
 * already listed (samePath) is dropped too. Each repository keeps its section under its new path.
 * Returns whether anything changed.
 */
export function mapRepos(ws: SectionedWorkspace, f: (path: string) => string | null): boolean {
  const repos: string[] = []
  const map: Record<string, string> = {}
  for (const r of ws.repos) {
    const to = f(r)
    if (to === null || repos.some((x) => samePath(x, to))) continue
    repos.push(to)
    const id = ws.sectionOf?.[r]
    if (id !== undefined) map[to] = id
  }
  const changed = repos.length !== ws.repos.length || repos.some((r, i) => r !== ws.repos[i])
  if (changed) ws.repos = repos
  if (ws.sectionOf) ws.sectionOf = map
  return changed
}
