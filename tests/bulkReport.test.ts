import { test } from 'node:test'
import assert from 'node:assert/strict'
import { bulkToast, isQuiet } from '../src/lib/bulkReport.ts'
import { setLocale } from '../src/lib/i18n/index.ts'
import type { BulkResult } from '../src/lib/api.ts'

const result = (outcome: BulkResult['outcome'], message = ''): BulkResult => ({
  path: `/r/${outcome}`,
  outcome,
  message,
  fetched: false,
})

test('isQuiet: up to date, or fetched without output', () => {
  assert.equal(isQuiet(result('up-to-date', 'Already up to date.')), true)
  assert.equal(isQuiet(result('fetched')), true)
  assert.equal(isQuiet(result('fetched', ' * [new branch] x -> origin/x')), false)
  assert.equal(isQuiet(result('updated')), false)
  assert.equal(isQuiet(result('skipped', 'diverged')), false)
})

test('bulkToast: counts in a fixed order, an error when one failed, details when one was skipped', async () => {
  await setLocale('en')
  const res = [result('error'), result('updated'), result('up-to-date'), result('updated'), result('skipped')]
  assert.deepEqual(bulkToast('Pull All', res, false), {
    kind: 'error',
    text: 'Pull All: 2 updated · 1 up to date · 1 skipped · 1 failed (details in the Console)',
  })
  assert.deepEqual(bulkToast('Fetch All', [result('fetched'), result('fetched')], false), {
    kind: 'success',
    text: 'Fetch All: 2 fetched',
  })
  assert.equal(bulkToast('Pull All', [result('skipped')], false).kind, 'success', 'skipped is no failure')
  assert.deepEqual(bulkToast('Fetch All', [], false), { kind: 'success', text: 'Fetch All: nothing to do' })
  assert.deepEqual(bulkToast('Fetch All', [result('fetched'), result('skipped')], true), {
    kind: 'info',
    text: 'Fetch All cancelled: 1 fetched · 1 skipped',
  })
})
