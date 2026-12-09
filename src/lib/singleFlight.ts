/**
 * Run `fn` one at a time per key: a call while it runs (a change that run may have missed) runs it
 * once more afterwards, shared by every call made meanwhile. The promise resolves after the run
 * that includes the call. `fn` handles its own errors; anything left is logged.
 */
export function singleFlight<K = void>(fn: (key: K) => Promise<unknown>): (key: K) => Promise<void> {
  type Run = { done: Promise<void>; again: Promise<void> | null }
  const runs = new Map<K, Run>()
  const start = (key: K) => {
    const run: Run = { done: Promise.resolve(), again: null }
    runs.set(key, run)
    run.done = Promise.resolve()
      .then(() => fn(key))
      .catch((e) => console.error(e))
      .then(() => {
        if (!run.again) runs.delete(key)
      })
    return run.done
  }
  return (key: K) => {
    const run = runs.get(key)
    if (!run) return start(key)
    return (run.again ??= run.done.then(() => start(key)))
  }
}
