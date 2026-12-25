import { sizeStore } from './ui'

/**
 * A panel size dragged with a splitter (`use:splitter={x.drag}`), clamped to min…max and kept
 * across restarts (see sizeStore). `max` as a function follows the room there is now: a smaller window
 * shrinks the panel, a larger one gives the kept size back. `axis` 'y' follows vertical movement; `invert`: the splitter
 * sits on the panel's left or top edge, so dragging left / up grows it.
 */
export function resizable(
  key: string,
  initial: number,
  min: number,
  max: number | (() => number),
  { axis = 'x', invert = false }: { axis?: 'x' | 'y'; invert?: boolean } = {},
) {
  const store = sizeStore(key, initial)
  let size = $state(store.get())
  const clamp = (n: number) => Math.max(min, Math.min(typeof max === 'function' ? max() : max, n))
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
    },
  }
}
