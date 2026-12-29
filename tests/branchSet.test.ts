import { test } from 'node:test'
import assert from 'node:assert/strict'
import { toggleRef, existingRefs, jumpKeepsSet, setAfterSwitch } from '../src/lib/branchSet.ts'

const order = ['refs/heads/a', 'refs/heads/b', 'refs/heads/c', 'refs/tags/d']
const [a, b, c, d] = order

test('an eye adds a branch to the set and takes it out again', () => {
  assert.deepEqual(toggleRef([], a), [a])
  assert.deepEqual(toggleRef([a], b), [a, b])
  assert.deepEqual(toggleRef([a, b], a), [b])
  // the last one out: all branches again
  assert.deepEqual(toggleRef([b], b), [])
})

test('a deleted branch leaves the set; HEAD and commits stay', () => {
  const refs = [{ full: a }, { full: d }]
  assert.deepEqual(existingRefs([a, b, 'HEAD', 'abc123', d], refs), [a, 'HEAD', 'abc123', d])
  // the only one gone: all branches again
  assert.deepEqual(existingRefs([b], refs), [])
})

test('a jump outside the set clears it, inside it keeps it', () => {
  assert.ok(jumpKeepsSet([], a, false))
  assert.ok(jumpKeepsSet([a, b], b, false))
  assert.ok(!jumpKeepsSet([a, b], c, false))
  // HEAD (current) shows the checked-out branch
  assert.ok(jumpKeepsSet(['HEAD'], c, true))
  assert.ok(!jumpKeepsSet(['HEAD'], c, false))
})

test('another repository or worktree keeps the current branch chosen, not the other branches', () => {
  assert.deepEqual(setAfterSwitch(['HEAD']), ['HEAD'])
  assert.deepEqual(setAfterSwitch([a, 'HEAD']), ['HEAD'])
  assert.deepEqual(setAfterSwitch([a, 'abc123']), [])
})
