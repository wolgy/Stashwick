import { nest, type Nest } from './nest'

/** Rows for showing a flat file list grouped by directory, IDEA style. */
export type TreeRow<T> =
  | { kind: 'dir'; key: string; dir: string; name: string; depth: number; count: number }
  | { kind: 'file'; key: string; item: T; depth: number }

// one collator: localeCompare with options builds one per comparison
const byName = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' }).compare

/**
 * Directories first, then files, both sorted by name. A directory whose only
 * content is one subdirectory is merged with it (`src/lib`). Contents of a
 * directory for which `collapsed(key)` is true are left out. `prefix` keeps keys
 * unique when the same folder appears in several lists (e.g. Staged and Changes).
 */
export function fileTree<T>(items: T[], pathOf: (t: T) => string, collapsed: (key: string) => boolean, prefix = ''): TreeRow<T>[] {
  const root = nest(items, (item) => {
    const path = pathOf(item)
    const t = path.replace(/\/+$/, '') // `sub/`: a nested repository, listed like a file
    const parts = t.split('/')
    const name = parts.pop()! + (t === path ? '' : '/')
    return { dirs: parts, name }
  })

  const rows: TreeRow<T>[] = []
  const walk = (n: Nest<T>, base: string, depth: number) => {
    for (const name of [...n.dirs.keys()].sort(byName)) {
      let label = name
      let node = n.dirs.get(name)!
      while (node.leaves.length === 0 && node.dirs.size === 1) {
        const [sub, child] = [...node.dirs][0]
        label += '/' + sub
        node = child
      }
      const dir = base ? `${base}/${label}` : label
      const key = prefix + dir
      rows.push({ kind: 'dir', key, dir, name: label, depth, count: node.count })
      if (!collapsed(key)) walk(node, dir, depth + 1)
    }
    for (const f of n.leaves.sort((a, b) => byName(a.name, b.name))) {
      rows.push({ kind: 'file', key: prefix + (base ? `${base}/${f.name}` : f.name), item: f.item, depth })
    }
  }
  walk(root, '', 0)
  return rows
}

/** Items whose path is inside `dir`. */
export const inDir = <T>(items: T[], pathOf: (t: T) => string, dir: string) => items.filter((t) => pathOf(t).startsWith(dir + '/'))
