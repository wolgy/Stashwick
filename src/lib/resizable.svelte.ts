import { sizeStore } from './ui'

/**
 * A panel size dragged with a splitter (`use:splitter={x.drag}`), clamped to min…max and kept
 * across restarts (see sizeStore). `axis` 'y' follows vertical movement; `invert`: the splitter
 * sits on the panel's left or top edge, so dragging left / up grows it.
 */
export function resizable(
  key: string,
  initial: number,
  min: number,
  max: number,
  { axis = 'x', invert = false }: { axis?: 'x' | 'y'; invert?: boolean } = {},
) {
  const store = sizeStore(key, initial)
  let size = $state(store.get())
  let start = 0
  return {
    get size() {
      return size
    },
    drag: {
      onStart: () => (start = size),
      onDelta: (dx: number, dy: number) => {
        const d = axis === 'x' ? dx : dy
        size = Math.max(min, Math.min(max, start + (invert ? -d : d)))
        store.set(size)
      },
    },
  }
}
