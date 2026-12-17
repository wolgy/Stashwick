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

/** The rows selected in the branch tree; `anchor` is where a Shift-click range starts. */
export interface TreeSelection {
  refs: string[]
  anchor: string | null
}

/**
 * The selection after a click on `ref`, as in IntelliJ: a plain click selects it alone, ⌘/Ctrl-click
 * ('toggle') adds or removes it, Shift-click ('range') selects the rows from the anchor to it.
 * `order`: the rows the tree shows, top to bottom.
 */
export function clickSelection(sel: TreeSelection, ref: string, order: string[], how: 'plain' | 'toggle' | 'range'): TreeSelection {
  if (how === 'toggle') return { refs: toggleRef(sel.refs, ref), anchor: ref }
  const a = sel.anchor === null ? -1 : order.indexOf(sel.anchor)
  const b = order.indexOf(ref)
  // the anchor stays, so the next Shift-click spans from it again
  if (how === 'range' && a >= 0 && b >= 0) return { refs: order.slice(Math.min(a, b), Math.max(a, b) + 1), anchor: sel.anchor }
  return { refs: [ref], anchor: ref }
}

/** A jump to the head of `ref` keeps the set when it shows that branch (`current`: it is checked
 * out, which `HEAD` in the set shows); outside the set, the jump clears it (all branches). */
export function jumpKeepsSet(set: string[], ref: string, current: boolean): boolean {
  return !set.length || set.includes(ref) || (current && set.includes('HEAD'))
}
