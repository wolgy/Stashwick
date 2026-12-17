// The branch and tag labels of a Log row: which ones show, in what order, and how they fold together.
import type { RefKind, RefLabel } from './api'

/** The kinds of label a row groups by. HEAD (a detached checkout) counts with the local branches. */
export type LabelGroup = 'local' | 'remote' | 'tag'

export interface RowLabel {
  name: string
  /** a local branch shown together with its upstream on the same commit: the upstream's remote (`origin & main`) */
  remote?: string
  kind: RefKind
  current: boolean
  group: LabelGroup
  /** compact: the other labels of the group, folded into this one */
  more: RowLabel[]
}

/** what a label reads: its name, or `origin & main` for a local branch and its upstream */
export const labelText = (l: RowLabel) => (l.remote ? `${l.remote} & ${l.name}` : l.name)

/**
 * Every branch and tag a label stands for, in the order it shows them: its own name, the upstream
 * folded into it (`origin & main` → `main`, `origin/main`), then (compact) the other labels of its group.
 */
export const labelRefs = (l: RowLabel): { name: string; kind: RefKind }[] =>
  [l, ...l.more].flatMap((x) => [{ name: x.name, kind: x.kind }, ...(x.remote ? [{ name: `${x.remote}/${x.name}`, kind: 'remote' as const }] : [])])

const GROUPS: LabelGroup[] = ['local', 'remote', 'tag']
const groupOf = (kind: RefKind): LabelGroup => (kind === 'head' ? 'local' : kind)

/**
 * A commit's labels in the order the Log shows them: the current branch (or detached HEAD), then local
 * branches, remote branches, tags. A local branch and its upstream on the same commit become one label
 * in the local group. Without `tags`, tags are left out. With `compact`, each group becomes one label:
 * its first one, with the others in `more`.
 *
 * `upstream`: local branch → the remote of its upstream, only for an upstream of the same name (`main` →
 * `origin` when `main` tracks `origin/main`).
 */
export function rowLabels(
  refs: RefLabel[],
  opts: { upstream: ReadonlyMap<string, string>; tags: boolean; compact: boolean },
): RowLabel[] {
  const remotes = new Set(refs.filter((r) => r.kind === 'remote').map((r) => r.name))
  /** the remote branches that show inside their local branch's label */
  const merged = new Set<string>()
  const rank = (l: RowLabel) => (l.current ? -1 : GROUPS.indexOf(l.group))
  const shown = refs
    .filter((r) => r.kind !== 'tag' || opts.tags)
    .map((r): RowLabel => {
      const up = r.kind === 'local' ? opts.upstream.get(r.name) : undefined
      const remote = up && remotes.has(`${up}/${r.name}`) ? up : undefined
      if (remote) merged.add(`${remote}/${r.name}`)
      return { name: r.name, remote, kind: r.kind, current: r.current, group: groupOf(r.kind), more: [] }
    })
    .filter((l) => !(l.kind === 'remote' && merged.has(l.name)))
    .sort((a, b) => rank(a) - rank(b))
  if (!opts.compact) return shown
  return GROUPS.flatMap((g) => {
    const [first, ...more] = shown.filter((l) => l.group === g)
    return first ? [{ ...first, more }] : []
  })
}
