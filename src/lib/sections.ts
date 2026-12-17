// Sections: optional, foldable headings in a workspace's repository list. A workspace without any
// looks and behaves as before. `ws.repos` stays the one ordered list of the workspace (Fetch All,
// Pull All, the Overview and the file watcher read it); `sectionOf` puts a repository under a
// section, and the sidebar shows each section's repositories in their `ws.repos` order.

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

/** The section `path` is in, or null. */
export function sectionIdOf(ws: SectionedWorkspace, path: string): string | null {
  const id = ws.sectionOf?.[path]
  return id && ws.sections?.some((s) => s.id === id) ? id : null
}

export interface RepoGroup {
  /** null: the repositories in no section, listed first */
  section: Section | null
  repos: string[]
}

/** The workspace's repositories by section, in sidebar order: those in none first, then each section (also empty ones). */
export function groupRepos(ws: SectionedWorkspace): RepoGroup[] {
  const groups: RepoGroup[] = [{ section: null, repos: [] }, ...(ws.sections ?? []).map((s) => ({ section: s, repos: [] as string[] }))]
  for (const r of ws.repos) {
    const id = sectionIdOf(ws, r)
    ;(groups.find((g) => (g.section?.id ?? null) === id) ?? groups[0]).repos.push(r)
  }
  return groups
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
  let id: string
  do id = Math.random().toString(36).slice(2, 10)
  while (ws.sections?.some((s) => s.id === id))
  ws.sections = [...(ws.sections ?? []), { id, name }]
  return id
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

/** Forget the section of a repository that left the workspace (`to` null) or moved to path `to`. */
export function renameInSections(ws: SectionedWorkspace, from: string, to: string | null) {
  const id = ws.sectionOf?.[from]
  if (id === undefined) return
  const map = { ...ws.sectionOf }
  delete map[from]
  if (to !== null) map[to] = id
  ws.sectionOf = map
}
