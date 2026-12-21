// The per-repository settings in Config (baseBranches, worktreeCopy, issueLinks): maps keyed by the
// repository's main checkout, so that its linked worktrees share them.
import { app } from './store.svelte'
import { normPath } from './paths'
import type { TrackerLink } from './links'

/** The key of `path`'s repository in the per-repository maps: its main checkout, written one way
 *  (normPath: git gives a worktree's main checkout with `/` on Windows too). */
export const repoConfigKey = (path: string) => normPath(app.summaries[path]?.main ?? path)

/** `map` (a per-repository config map) with `value` for `path`'s repository, or without its entry when null. */
export function withRepoEntry<T>(map: Record<string, T>, path: string, value: T | null): Record<string, T> {
  const all = { ...map }
  if (value) all[repoConfigKey(path)] = value
  else delete all[repoConfigKey(path)]
  return all
}

/** The base branch chosen for `path`'s repository with Use as Base Branch…, or undefined (automatic). */
export const chosenBase = (path: string | null) => (path ? app.config.baseBranches[repoConfigKey(path)] : undefined)

/** `path`'s repository's own tracker references in commit messages, or null (see links.ts). */
export const trackerLink = (path: string | null): TrackerLink | null => (path ? (app.config.issueLinks[repoConfigKey(path)] ?? null) : null)
