import type { RefLabel } from './bindings/RefLabel'

/**
 * The refs on a commit that get a submenu in the Log's commit menu (as IntelliJ IDEA): local branches
 * except the current one (merging or rebasing it onto itself does nothing) and remote branches, local
 * ones first; and the tags.
 */
export function commitMenuRefs(refs: RefLabel[]): { branches: RefLabel[]; tags: RefLabel[] } {
  const of = (kind: RefLabel['kind']) => refs.filter((r) => r.kind === kind && !r.current)
  return { branches: [...of('local'), ...of('remote')], tags: of('tag') }
}

/**
 * `items` as they are when there are at most `max`, else one item made by `group` that holds them
 * (a "Branches ▸" submenu), so the menu doesn't grow with every ref on the commit.
 */
export function nestIfMore<T>(items: T[], max: number, group: (items: T[]) => T): T[] {
  return items.length > max ? [group(items)] : items
}
