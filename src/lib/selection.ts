// Multi-selection in a list, as in IntelliJ: a plain click selects one row, ⌘/Ctrl-click adds or
// removes one, Shift-click selects the rows from the anchor (the last row clicked without Shift) to it.
// The branch tree, the Log's commits and the Commit tab's files select this way.
import { mod } from './ui'

/** The rows selected, by key; `anchor` is where a Shift-click range starts. */
export interface Selection {
  keys: string[]
  anchor: string | null
}

export type ClickKind = 'plain' | 'toggle' | 'range'

/** What a click does to the selection: ⌘/Ctrl wins over Shift. */
export const clickKind = (e: MouseEvent): ClickKind => (mod(e) ? 'toggle' : e.shiftKey ? 'range' : 'plain')

/**
 * The selection after a click on `key`. `order`: the keys of the rows shown, top to bottom. A range
 * whose anchor is no longer shown (folded, filtered out, gone) is a plain click.
 */
export function clickSelection(sel: Selection, key: string, order: string[], how: ClickKind): Selection {
  if (how === 'toggle') {
    const keys = sel.keys.includes(key) ? sel.keys.filter((k) => k !== key) : [...sel.keys, key]
    return { keys, anchor: key }
  }
  const a = sel.anchor === null ? -1 : order.indexOf(sel.anchor)
  const b = order.indexOf(key)
  // the anchor stays, so the next Shift-click spans from it again
  if (how === 'range' && a >= 0 && b >= 0) return { keys: order.slice(Math.min(a, b), Math.max(a, b) + 1), anchor: sel.anchor }
  return { keys: [key], anchor: key }
}
