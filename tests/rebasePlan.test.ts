import { test } from 'node:test'
import assert from 'node:assert/strict'
import { planGroups, planErrors, planSteps, planUnchanged, groupMessage, type PlanRow } from '../src/lib/rebasePlan.ts'
import type { RebaseAction } from '../src/lib/api.ts'

/** rows a…e, oldest first as the list shows them, each picked unless `actions` says otherwise */
const plan = (actions: Partial<Record<string, RebaseAction>> = {}, msgs: Record<string, string> = {}): PlanRow[] =>
  ['a', 'b', 'c', 'd', 'e'].map((h) => ({ c: { hash: h, message: `msg ${h}` }, action: actions[h] ?? 'pick', msg: msgs[h] ?? `msg ${h}` }))

test('squash and fixup rows combine into the kept commit above them; dropped rows into none', () => {
  const rows = plan({ b: 'squash', c: 'fixup', d: 'drop' })
  assert.deepEqual(planGroups(rows), [
    { lead: 0, members: [1, 2], bad: false },
    { lead: 4, members: [], bad: false },
  ])
  // a squash at the top has nothing to combine into
  assert.deepEqual(planGroups(plan({ a: 'fixup' }))[0], { lead: 0, members: [], bad: true })
})

test('the combined message: the kept and the squashed messages, not the fixups; a hand-edited one wins', () => {
  const rows = plan({ a: 'reword', b: 'squash', c: 'fixup' }, { a: 'new a' })
  const [g] = planGroups(rows)
  assert.equal(groupMessage(rows, g, {}), 'new a\n\nmsg b')
  assert.equal(groupMessage(rows, g, { a: 'by hand' }), 'by hand')
  // without a squash: the reworded message, or null to keep its own
  const fixedUp = plan({ b: 'fixup' })
  assert.equal(groupMessage(fixedUp, planGroups(fixedUp)[0], {}), null)
})

test('the steps carry each group message on its kept commit only', () => {
  const rows = plan({ b: 'squash', d: 'reword' }, { d: 'new d' })
  const steps = planSteps(rows, planGroups(rows), {})
  assert.deepEqual(
    steps.map((s) => [s.hash, s.action, s.message]),
    [
      ['a', 'pick', 'msg a\n\nmsg b'],
      ['b', 'squash', null],
      ['c', 'pick', null],
      ['d', 'reword', 'new d'],
      ['e', 'pick', null],
    ],
  )
})

test('a plan that would fail is refused before it runs', () => {
  const kinds = (rows: PlanRow[], combined: Record<string, string> = {}) => planErrors(rows, planGroups(rows), combined).map((e) => e.kind)
  assert.deepEqual(kinds(plan()), [])
  assert.deepEqual(kinds(plan({ a: 'squash' })), ['cantCombine'])
  assert.deepEqual(kinds(plan({ a: 'drop', b: 'drop', c: 'drop', d: 'drop', e: 'drop' })), ['allDropped'])
  assert.deepEqual(kinds(plan({ c: 'reword' }, { c: '  \n' })), ['emptyMessage'])
  assert.deepEqual(kinds(plan({ b: 'squash' }), { a: '' }), ['emptyMessage'])
})

test('picking everything in order, or rewording to the same message, changes nothing', () => {
  const original = plan().map((r) => r.c)
  assert.ok(planUnchanged(plan(), original))
  assert.ok(planUnchanged(plan({ b: 'reword' }, { b: 'msg b \n' }), original))
  assert.ok(!planUnchanged(plan({ b: 'reword' }, { b: 'other' }), original))
  assert.ok(!planUnchanged(plan({ e: 'drop' }), original))
  assert.ok(!planUnchanged(plan().reverse(), original))
})
