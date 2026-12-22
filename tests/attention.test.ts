import { test } from 'node:test'
import assert from 'node:assert/strict'
import { attentionOf, NEEDS_ATTENTION } from '../src/lib/attention.ts'
import type { RepoSummary } from '../src/lib/bindings/RepoSummary.ts'

const summary = (s: Partial<RepoSummary>): RepoSummary => ({
  path: '/r',
  branch: 'main',
  upstream: 'origin/main',
  ahead: 0,
  behind: 0,
  changes: 0,
  changesCapped: false,
  conflicts: 0,
  state: '',
  error: null,
  linked: false,
  main: null,
  lastActivity: 0,
  worktrees: [],
  ...s,
})
const level = (s: Partial<RepoSummary>, failed = false) =>
  attentionOf(summary(s), failed ? { path: '/r', outcome: 'error', message: 'no network\nmore', fetched: false } : undefined).level

test('the level is that of the most urgent reason', () => {
  assert.equal(level({}), 0)
  assert.equal(level({ changes: 3 }), 1)
  assert.equal(level({ changes: 3, behind: 1 }), 2)
  assert.equal(level({ ahead: 1, behind: 1 }), 3)
  assert.equal(level({}, true), 3)
  assert.equal(level({ state: 'merging' }), 4)
  assert.equal(level({ error: 'not a repository' }), 4)
  // conflicted files count as conflicts, not as uncommitted changes
  const a = attentionOf(summary({ changes: 2, conflicts: 2 }), undefined)
  assert.equal(a.level, 4)
  assert.equal(a.reasons.length, 1)
})

test('needing attention means behind or worse: ahead or uncommitted changes alone do not', () => {
  const needs = (s: Partial<RepoSummary>, failed = false) => level(s, failed) >= NEEDS_ATTENTION
  assert.ok(!needs({ ahead: 2, changes: 5 }))
  assert.ok(needs({ behind: 1 }))
  assert.ok(needs({}, true))
  assert.ok(needs({ conflicts: 1 }))
  // not loaded yet: nothing to say
  assert.equal(attentionOf(undefined, undefined).level, 0)
})

test('every reason is listed, the failed fetch by its first line', () => {
  const a = attentionOf(summary({ behind: 2, changes: 1, state: 'rebasing' }), {
    path: '/r',
    outcome: 'error',
    message: 'no network\nmore',
    fetched: false,
  })
  assert.equal(a.reasons.length, 4)
  assert.ok(a.reasons.some((r) => r.includes('no network') && !r.includes('more')))
})
