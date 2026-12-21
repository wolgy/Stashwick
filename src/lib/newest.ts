/**
 * Newest request wins. A view loads something for what the user picked (a commit, a file) and
 * picks again before the answer is back; the answers can come back in any order, and a slow answer
 * to an older request must not overwrite a newer one. Each request is applied only if no request
 * started after it and none was cancelled since.
 *
 * Not singleFlight: that runs one at a time and waits for the run; this lets requests overlap and
 * drops the stale answers.
 */
export type Newest = {
  /** Start a request; the returned check says whether it is still the newest (for steps that await more than once). */
  begin(): () => boolean
  /** Start a request whose answer is `reply`: hand its value to `done`, or its error to `fail`, only if still the newest. */
  run<T>(reply: Promise<T>, done: (value: T) => void, fail: (error: unknown) => void): Promise<void>
  /** Drop whatever is in flight (another repository, nothing to load any more). */
  cancel(): void
}

export function newest(): Newest {
  let latest = 0
  const begin = () => {
    const id = ++latest
    return () => id === latest
  }
  return {
    begin,
    run(reply, done, fail) {
      const current = begin()
      return reply.then(
        (value) => {
          if (current()) done(value)
        },
        (error) => {
          if (current()) fail(error)
        },
      )
    },
    cancel() {
      latest++
    },
  }
}
