/**
 * The Log's branch tree groups branches into folders by the `/` in their names, as IntelliJ IDEA does:
 * `fix/login` and `fix/logout` go under a folder `fix`, `feature/ui/menu` under `feature` › `ui`.
 */
import { nest, type Nest } from './nest'

export type FolderRow<T> =
  | {
      kind: 'dir'
      /** the folder's path within its section, e.g. `feature/ui` */
      key: string
      /** the folder's own name, e.g. `ui` */
      name: string
      /** nesting level: 0 for a folder at the top of its section */
      depth: number
      /** the branches in it, also in its subfolders */
      count: number
      open: boolean
    }
  | {
      kind: 'leaf'
      key: string
      item: T
      /** the name without its folders, e.g. `menu` for `feature/ui/menu` */
      name: string
      depth: number
    }

/**
 * `items` as tree rows: at each level the folders first (by name), then the branches in the order
 * given. The rows inside a closed folder are left out.
 * `name`: an item's name within its section (a remote branch without `origin/`);
 * `isOpen(path)`: whether the folder at `path` (e.g. `feature/ui`) is open.
 */
export function folderRows<T>(items: T[], name: (item: T) => string, isOpen: (path: string) => boolean): FolderRow<T>[] {
  const root = nest(items, (item) => {
    const full = name(item)
    const parts = full.split('/')
    // `a//b` or a trailing `/` (not valid branch names, but the name comes from git): no empty folders
    return { dirs: parts.slice(0, -1).filter(Boolean), name: parts[parts.length - 1] || full }
  })
  const rows: FolderRow<T>[] = []
  const walk = (f: Nest<T>, path: string, depth: number) => {
    for (const [n, d] of [...f.dirs].sort(([a], [b]) => a.localeCompare(b))) {
      const key = path ? `${path}/${n}` : n
      const open = isOpen(key)
      rows.push({ kind: 'dir', key, name: n, depth, count: d.count, open })
      if (open) walk(d, key, depth + 1)
    }
    for (const l of f.leaves) rows.push({ kind: 'leaf', key: `${path}\0${l.name}`, item: l.item, name: l.name, depth })
  }
  walk(root, '', 0)
  return rows
}
