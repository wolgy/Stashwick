// The Log's branch filter is a set of revisions: the full names of the branches and tags it shows
// (`refs/heads/x`, unambiguous where a tag and a branch share a name), `HEAD` for the current branch,
// or a commit Show in Log filtered on. Empty: all branches. The eyes in the branch tree add and
// remove branches; "Show in Log Only" replaces the set with the branches selected in the tree.

/** `ref` added to the set, or taken out when it is in it already (an eye's click) */
export function toggleRef(set: string[], ref: string): string[] {
  return set.includes(ref) ? set.filter((r) => r !== ref) : [...set, ref]
}

/** The set without the branches and tags that no longer exist (deleted, pruned by a fetch): git log
 * fails on a revision it doesn't know. `HEAD` and commits stay. `refs`: the full names that exist. */
export function existingRefs(set: string[], refs: { full: string }[]): string[] {
  const have = new Set(refs.map((b) => b.full))
  return set.filter((r) => !r.startsWith('refs/') || have.has(r))
}

/** The set for another repository or worktree: the current branch stays chosen (`HEAD` is the branch
 * checked out there), while the other branches and commits belong to the one left. */
export const setAfterSwitch = (set: string[]): string[] => (set.includes('HEAD') ? ['HEAD'] : [])

/** The one revision the set shows, when it is one (Show in Log's ref, a branch for ⌘C). */
export const soleRef = (set: string[]): string | null => (set.length === 1 ? set[0] : null)

/** A jump to the head of `ref` keeps the set when it shows that branch (`current`: it is checked
 * out, which `HEAD` in the set shows); outside the set, the jump clears it (all branches). */
export function jumpKeepsSet(set: string[], ref: string, current: boolean): boolean {
  return !set.length || set.includes(ref) || (current && set.includes('HEAD'))
}
