/**
 * The nesting both trees start from (the Log's branch folders, the changed-file trees): items placed
 * by their path into nested folders, each counting the items in it and in its subfolders. How a
 * path splits, and how the folders are then ordered and shown, is each tree's own.
 */
export interface Nest<T> {
  dirs: Map<string, Nest<T>>
  /** the items directly in this folder, in the order given */
  leaves: { name: string; item: T }[]
  /** the items in this folder and all its subfolders */
  count: number
}

/** `split(item)`: the folders the item is in, outermost first, and its own name. */
export function nest<T>(items: T[], split: (item: T) => { dirs: string[]; name: string }): Nest<T> {
  const newNest = (): Nest<T> => ({ dirs: new Map(), leaves: [], count: 0 })
  const root = newNest()
  for (const item of items) {
    const { dirs, name } = split(item)
    let n = root
    n.count++
    for (const d of dirs) {
      let sub = n.dirs.get(d)
      if (!sub) n.dirs.set(d, (sub = newNest()))
      n = sub
      n.count++
    }
    n.leaves.push({ name, item })
  }
  return root
}
