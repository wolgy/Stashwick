import { test } from 'node:test'
import assert from 'node:assert/strict'
import { singleFlight } from '../src/lib/singleFlight.ts'

const tick = () => new Promise((r) => setTimeout(r, 0))

test('calls while a run is going share one more run afterwards', async () => {
  const runs: number[] = []
  let release!: () => void
  let n = 0
  const f = singleFlight(async () => {
    const id = ++n
    runs.push(id)
    if (id === 1) await new Promise<void>((r) => (release = r))
  })
  const first = f()
  await tick()
  const second = f()
  const third = f()
  assert.equal(second, third, 'calls made meanwhile share the next run')
  assert.deepEqual(runs, [1])
  release()
  await Promise.all([first, second, third])
  assert.deepEqual(runs, [1, 2], 'one run more, not two')
  await f()
  assert.deepEqual(runs, [1, 2, 3], 'idle again: a call starts a run')
})

test('runs are per key, and a failing run is logged without breaking the next', async () => {
  const seen: string[] = []
  const errors: unknown[] = []
  const log = console.error
  console.error = (e: unknown) => errors.push(e)
  try {
    const f = singleFlight(async (k: string) => {
      seen.push(k)
      if (k === 'bad') throw new Error('boom')
    })
    await Promise.all([f('a'), f('b'), f('bad')])
    await f('bad')
    assert.deepEqual(seen, ['a', 'b', 'bad', 'bad'])
    assert.equal(errors.length, 2)
  } finally {
    console.error = log
  }
})
