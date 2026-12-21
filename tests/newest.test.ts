import { test } from 'node:test'
import assert from 'node:assert/strict'
import { newest } from '../src/lib/newest.ts'

/** a promise settled by hand, to make answers arrive in the order a test needs */
function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

test('a slow answer to an older request does not overwrite a newer one', async () => {
  const load = newest()
  const shown: string[] = []
  const older = deferred<string>()
  const newer = deferred<string>()
  const fail = () => assert.fail('no error expected')
  const first = load.run(older.promise, (v) => shown.push(v), fail)
  const second = load.run(newer.promise, (v) => shown.push(v), fail)
  newer.resolve('newer')
  await second
  older.resolve('older')
  await first
  assert.deepEqual(shown, ['newer'])
})

test('an error reaches fail only while its request is the newest', async () => {
  const load = newest()
  const errors: unknown[] = []
  const stale = deferred<string>()
  const pending = load.run(
    stale.promise,
    () => assert.fail('rejected'),
    (e) => errors.push(e),
  )
  const newer = load.run(
    Promise.reject('boom'),
    () => assert.fail('rejected'),
    (e) => errors.push(e),
  )
  await newer
  stale.reject('old')
  await pending
  assert.deepEqual(errors, ['boom'])
})

test('cancel drops what is in flight; begin checks a request across several steps', async () => {
  const load = newest()
  const shown: string[] = []
  const reply = deferred<string>()
  const pending = load.run(
    reply.promise,
    (v) => shown.push(v),
    () => assert.fail('no error expected'),
  )
  load.cancel()
  reply.resolve('late')
  await pending
  assert.deepEqual(shown, [])

  const isNewest = load.begin()
  assert.equal(isNewest(), true)
  load.begin()
  assert.equal(isNewest(), false, 'a newer request started')
})
