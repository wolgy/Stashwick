import { test } from 'node:test'
import assert from 'node:assert/strict'
import { clickSelection, type Selection } from '../src/lib/selection.ts'

const order = ['a', 'b', 'c', 'd']
const [a, b, c, d] = order

test('clicks select as in IntelliJ', () => {
  const none: Selection = { keys: [], anchor: null }
  let s = clickSelection(none, b, order, 'plain')
  assert.deepEqual(s, { keys: [b], anchor: b })
  s = clickSelection(s, d, order, 'toggle')
  assert.deepEqual(s, { keys: [b, d], anchor: d })
  s = clickSelection(s, b, order, 'toggle')
  assert.deepEqual(s, { keys: [d], anchor: b })
  // a range from the anchor, either way, keeping the anchor
  s = clickSelection({ keys: [b], anchor: b }, d, order, 'range')
  assert.deepEqual(s, { keys: [b, c, d], anchor: b })
  s = clickSelection(s, a, order, 'range')
  assert.deepEqual(s, { keys: [a, b], anchor: b })
  // no anchor, or one that is no longer shown (folded, filtered out): a plain click
  assert.deepEqual(clickSelection(none, c, order, 'range'), { keys: [c], anchor: c })
  assert.deepEqual(clickSelection({ keys: ['gone'], anchor: 'gone' }, c, order, 'range'), { keys: [c], anchor: c })
  s = clickSelection({ keys: [a, b, c], anchor: a }, c, order, 'plain')
  assert.deepEqual(s, { keys: [c], anchor: c })
})
