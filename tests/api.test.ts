import { test } from 'node:test'
import assert from 'node:assert/strict'
import { IpcError } from '../src/lib/api.ts'

test('a command error reads as its message and keeps its code', () => {
  const e = new IpcError('error: the branch "x" is not fully merged', 'branch-not-merged')
  // every view shows errors with String(e): no "Error: " in front
  assert.equal(String(e), 'error: the branch "x" is not fully merged')
  assert.equal(`${e}`, e.message)
  assert.equal(e.code, 'branch-not-merged')
  assert.ok(e instanceof Error)
})
