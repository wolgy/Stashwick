import { test } from 'node:test'
import assert from 'node:assert/strict'
import { parseViewed, setViewed, dropStaleViewed, VIEWED_MAX, VIEWED_DAYS, type ViewedStore } from '../src/lib/viewed.ts'

const DAY = 24 * 60 * 60 * 1000
const now = 1_000 * DAY
const entry = (t: number, repo = '/r') => ({ t, repo, files: { 'a.txt': 'f1' } })

test('parseViewed: nothing stored or damaged JSON reads as no marks', () => {
  assert.deepEqual(parseViewed(null), {})
  assert.deepEqual(parseViewed('{not json'), {})
  assert.deepEqual(parseViewed('null'), {})
  assert.deepEqual(parseViewed('{"k":{"t":1,"repo":"/r","files":{}}}'), { k: { t: 1, repo: '/r', files: {} } })
})

test('setViewed: keeps the most recently saved comparisons, drops one left without marks', () => {
  const s: ViewedStore = {}
  for (let i = 0; i < VIEWED_MAX; i++) s[`k${i}`] = entry(now - (i + 1) * 1000)
  setViewed(s, 'new', 'C:\\r\\', { 'b.txt': 'f2' }, now)
  assert.equal(Object.keys(s).length, VIEWED_MAX)
  assert.deepEqual(s.new, { t: now, repo: 'C:/r', files: { 'b.txt': 'f2' } })
  assert.equal(s[`k${VIEWED_MAX - 1}`], undefined, 'the oldest went')
  setViewed(s, 'new', '/r', {}, now)
  assert.equal(s.new, undefined)
})

test('dropStaleViewed: gone checkouts, entries unused for too long, and ones without a time', () => {
  const s = {
    fresh: entry(now - (VIEWED_DAYS - 1) * DAY),
    old: entry(now - (VIEWED_DAYS + 1) * DAY),
    gone: entry(now, '/gone'),
    noTime: { repo: '/r', files: {} },
    nanTime: entry(NaN),
  } as unknown as ViewedStore
  assert.equal(dropStaleViewed(s, new Set(['/gone']), now), true)
  assert.deepEqual(Object.keys(s), ['fresh'])
  assert.equal(dropStaleViewed(s, new Set(), now), false)
})
