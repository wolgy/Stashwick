import { sizeStore } from './ui'

/**
 * A panel size dragged with a splitter (`use:splitter={x.drag}`), clamped to min…max and kept
 * across restarts (see sizeStore). `leave`: what the panel leaves of the container it and the
 * splitter are in, so a size kept from a larger window doesn't push out its neighbour in a smaller
 * one; back in the larger one, the panel has its kept size again. `axis` 'y' follows vertical
 * movement; `invert`: the splitter sits on the panel's left or top edge, so dragging left / up grows it.
 */
export function resizable(
  key: string,
  initial: number,
  min: number,
  max: number,
  { leave, axis = 'x', invert = false }: { leave: number; axis?: 'x' | 'y'; invert?: boolean },
) {
  const store = sizeStore(key, initial)
  let size = $state(store.get())
  /** the container's size; Infinity until it is known */
  let room = $state(Infinity)
  const clamp = (n: number) => Math.max(min, Math.min(max, room - leave, n))
  let start = 0
  return {
    get size() {
      return clamp(size)
    },
    drag: {
      onStart: () => (start = clamp(size)),
      onDelta: (dx: number, dy: number) => {
        const d = axis === 'x' ? dx : dy
        const n = clamp(start + (invert ? -d : d))
        // against its limit nothing moves: a larger size kept for a larger window stays
        if (n === clamp(size)) return
        size = n
        store.set(size)
      },
      // 0 while the view is hidden
      onRoom: (box: HTMLElement) => (room = (axis === 'x' ? box.clientWidth : box.clientHeight) || room),
    },
  }
}
