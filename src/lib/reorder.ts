// Drag to reorder a list with pointer events (HTML5 drag & drop is unreliable in the webview): the
// sidebar's repositories and the interactive rebase's commits.

/** How far (px) the pointer moves before a press becomes a drag, so a click that wobbles stays a click. */
export const DRAG_THRESHOLD = 5
/** Within this distance (px) of the list's top or bottom edge, dragging scrolls the list… */
export const EDGE_ZONE = 20
/** …by this much (px) per pointer move. */
export const EDGE_STEP = 8

/** Whether a press at `startY` has moved far enough to `y` to be a drag. */
export const dragStarted = (startY: number, y: number) => Math.abs(y - startY) >= DRAG_THRESHOLD

/**
 * The gap a drop at `y` lands in among `rows` (their boxes, top to bottom): before the first row whose
 * middle is below the pointer; `rows.length` when the pointer is below every middle.
 */
export function dropIndex(rows: readonly { top: number; height: number }[], y: number): number {
  const i = rows.findIndex((r) => y < r.top + r.height / 2)
  return i < 0 ? rows.length : i
}

/** How far to scroll a list (its box) while dragging at `y`: up near its top edge, down near its bottom. */
export function edgeScroll(list: { top: number; bottom: number }, y: number): number {
  if (y < list.top + EDGE_ZONE) return -EDGE_STEP
  if (y > list.bottom - EDGE_ZONE) return EDGE_STEP
  return 0
}

/** While dragging over `list`: the gap the pointer is at among its rows (`rows`: a selector), scrolling
 * the list when the pointer is near one of its edges. */
export function dragOver(list: HTMLElement, rows: string, y: number): number {
  const boxes = [...list.querySelectorAll<HTMLElement>(rows)].map((el) => el.getBoundingClientRect())
  const to = dropIndex(boxes, y)
  const d = edgeScroll(list.getBoundingClientRect(), y)
  if (d) list.scrollTop += d
  return to
}
