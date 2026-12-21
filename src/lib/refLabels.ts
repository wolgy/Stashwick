// The branch and tag labels of a Log row: which ones show, in what order, and how they fold together.
import type { RefKind, RefLabel } from './api'

/** The kinds of label a row groups by. HEAD (a detached checkout) counts with the local branches. */
export type LabelGroup = 'local' | 'remote' | 'tag'

export interface RowLabel {
  name: string
  /** a local branch shown together with a remote branch of the same name on the same commit: that remote (`origin & main`) */
  remote?: string
  kind: RefKind
  current: boolean
  group: LabelGroup
  /** compact: the row's other labels, folded into this one */
  more: RowLabel[]
}

/** what a label reads: its name, or `origin & main` for a local branch and its upstream */
export const labelText = (l: RowLabel) => (l.remote ? `${l.remote} & ${l.name}` : l.name)

/**
 * Every branch and tag a label stands for, in the order it shows them: its own name, the remote branch
 * folded into it (`origin & main` → `main`, `origin/main`), then (compact) the row's other labels.
 */
export const labelRefs = (l: RowLabel): { name: string; kind: RefKind }[] =>
  [l, ...l.more].flatMap((x) => [
    { name: x.name, kind: x.kind },
    ...(x.remote ? [{ name: `${x.remote}/${x.name}`, kind: 'remote' as const }] : []),
  ])

const GROUPS: LabelGroup[] = ['local', 'remote', 'tag']
const groupOf = (kind: RefKind): LabelGroup => (kind === 'head' ? 'local' : kind)

/**
 * A commit's labels in the order the Log shows them: the current branch (or detached HEAD), then local
 * branches, remote branches, tags. A local branch and a remote branch of the same name on the same commit
 * become one label in the local group (`origin & main`), as in IntelliJ IDEA, whether or not the local one
 * tracks it: its upstream's remote first, else the first such remote branch. Without `tags`, tags are left
 * out. With `compact`, the row has one label: the first one, with all the others in `more`.
 *
 * `upstream`: local branch → the remote of its upstream, only for an upstream of the same name (`main` →
 * `origin` when `main` tracks `origin/main`). `remoteOf`: remote branch → its remote (`origin/main` →
 * `origin`), for remotes with a `/` in their name; a remote branch not in it splits at its first `/`.
 */
export function rowLabels(
  refs: RefLabel[],
  opts: { upstream: ReadonlyMap<string, string>; remoteOf?: ReadonlyMap<string, string>; tags: boolean; compact: boolean },
): RowLabel[] {
  /** the remote branches on the commit by their name on the remote: `main` → `origin/main`, `fork/main` */
  const byBranch = new Map<string, string[]>()
  for (const r of refs) {
    if (r.kind !== 'remote') continue
    const remote = opts.remoteOf?.get(r.name) ?? r.name.split('/')[0]
    const branch = r.name.slice(remote.length + 1)
    const remotes = byBranch.get(branch) ?? []
    remotes.push(remote)
    byBranch.set(branch, remotes)
  }
  /** the remote branches that show inside their local branch's label */
  const merged = new Set<string>()
  const rank = (l: RowLabel) => (l.current ? -1 : GROUPS.indexOf(l.group))
  const shown = refs
    .filter((r) => r.kind !== 'tag' || opts.tags)
    .map((r): RowLabel => {
      let remote: string | undefined
      if (r.kind === 'local') {
        const there = (byBranch.get(r.name) ?? []).filter((x) => !merged.has(`${x}/${r.name}`))
        const up = opts.upstream.get(r.name)
        remote = up && there.includes(up) ? up : there[0]
        if (remote) merged.add(`${remote}/${r.name}`)
      }
      return { name: r.name, remote, kind: r.kind, current: r.current, group: groupOf(r.kind), more: [] }
    })
    .filter((l) => !(l.kind === 'remote' && merged.has(l.name)))
    .sort((a, b) => rank(a) - rank(b))
  if (!opts.compact || !shown.length) return shown
  const [first, ...more] = shown
  return [{ ...first, more }]
}

/** The tooltip over a row's labels: every branch and tag of the row, one line per group (the labels'
 * tag icons tell the kinds apart). */
export function labelsTip(labels: RowLabel[]): string {
  const lines = new Map<LabelGroup, string[]>()
  for (const label of labels) {
    for (const x of [label, ...label.more]) {
      const names = lines.get(x.group) ?? []
      names.push(labelText(x))
      lines.set(x.group, names)
    }
  }
  return [...lines.values()].map((names) => names.join(', ')).join('\n')
}

const STACK_ORDER: Record<RefKind, number> = { head: 0, local: 1, remote: 2, tag: 3 }
/** A label's tag icons (see RefIcons), front first: the current branch (HEAD), then local branches,
 * remote branches, tags, as IntelliJ IDEA stacks them. `refs`: labelRefs of a label, `current` its. */
export function stackOf(refs: { kind: RefKind }[], current: boolean): { kind: RefKind; current: boolean }[] {
  return refs
    .map((r, i) => ({ kind: r.kind, current: i === 0 && current }))
    .sort((a, b) => +b.current - +a.current || STACK_ORDER[a.kind] - STACK_ORDER[b.kind])
}
