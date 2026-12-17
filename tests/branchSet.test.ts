import { test } from 'node:test'
import assert from 'node:assert/strict'
import { toggleRef, existingRefs, clickSelection, jumpKeepsSet, type TreeSelection } from '../src/lib/branchSet.ts'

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

test('tree clicks select as in IntelliJ', () => {
  const none: TreeSelection = { refs: [], anchor: null }
  let s = clickSelection(none, b, order, 'plain')
  assert.deepEqual(s, { refs: [b], anchor: b })
  s = clickSelection(s, d, order, 'toggle')
  assert.deepEqual(s, { refs: [b, d], anchor: d })
  s = clickSelection(s, b, order, 'toggle')
  assert.deepEqual(s, { refs: [d], anchor: b })
  // a range from the anchor, either way, keeping the anchor
  s = clickSelection({ refs: [b], anchor: b }, d, order, 'range')
  assert.deepEqual(s, { refs: [b, c, d], anchor: b })
  s = clickSelection(s, a, order, 'range')
  assert.deepEqual(s, { refs: [a, b], anchor: b })
  // no anchor, or one that is no longer shown (folded, filtered out): a plain click
  assert.deepEqual(clickSelection(none, c, order, 'range'), { refs: [c], anchor: c })
  assert.deepEqual(clickSelection({ refs: ['refs/heads/gone'], anchor: 'refs/heads/gone' }, c, order, 'range'), { refs: [c], anchor: c })
  s = clickSelection({ refs: [a, b, c], anchor: a }, c, order, 'plain')
  assert.deepEqual(s, { refs: [c], anchor: c })
})

test('a jump outside the set clears it, inside it keeps it', () => {
  assert.ok(jumpKeepsSet([], a, false))
  assert.ok(jumpKeepsSet([a, b], b, false))
  assert.ok(!jumpKeepsSet([a, b], c, false))
  // HEAD (current) shows the checked-out branch
  assert.ok(jumpKeepsSet(['HEAD'], c, true))
  assert.ok(!jumpKeepsSet(['HEAD'], c, false))
})
