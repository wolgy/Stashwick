import { test } from 'node:test'
import assert from 'node:assert/strict'
import { fetchDue } from '../src/lib/fetchDue.ts'

test('auto fetch waits the interval, longer after repeated failures, and never stops for good', () => {
  const min = 60_000
  const due = (failures: number, after: number) => fetchDue({ at: 0, failures }, 10, after * min)
  assert.ok(fetchDue(undefined, 10, 0), 'not fetched yet')
  assert.deepEqual([due(0, 9), due(0, 10)], [false, true])
  assert.deepEqual([due(1, 9), due(1, 10)], [false, true], 'one failure: tried again as usual')
  assert.deepEqual([due(2, 19), due(2, 20)], [false, true])
  assert.deepEqual([due(50, 319), due(50, 320)], [false, true], 'the wait has a limit')
  assert.ok(!fetchDue({ at: 0, failures: 0 }, 0, 1000), 'an interval of 0 in the config file is a minute')
})
