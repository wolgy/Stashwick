import { test } from 'node:test'
import assert from 'node:assert/strict'
import { rowLabels, labelText, labelRefs } from '../src/lib/refLabels.ts'
import type { RefLabel } from '../src/lib/api.ts'

const local = (name: string, current = false): RefLabel => ({ name, kind: 'local', current })
const remote = (name: string): RefLabel => ({ name, kind: 'remote', current: false })
const tag = (name: string): RefLabel => ({ name, kind: 'tag', current: false })
const none = new Map<string, string>()
const names = (refs: RefLabel[], opts: Partial<Parameters<typeof rowLabels>[1]> = {}) =>
  rowLabels(refs, { upstream: none, tags: true, compact: false, ...opts }).map((l) => labelText(l) + (l.more.length ? ` +${l.more.length}` : ''))

test('the current branch, then local branches, remote branches, tags', () => {
  assert.deepEqual(names([tag('v1'), remote('origin/x'), local('a'), local('b', true)]), ['b', 'a', 'origin/x', 'v1'])
})

test('a detached HEAD comes first', () => {
  assert.deepEqual(names([tag('v1'), { name: 'HEAD', kind: 'head', current: true }]), ['HEAD', 'v1'])
})

test('tags are left out when off', () => {
  assert.deepEqual(names([tag('v1'), local('a')], { tags: false }), ['a'])
  assert.deepEqual(names([tag('v1')], { tags: false }), [])
})

test('a local branch and its upstream on the same commit are one label', () => {
  const upstream = new Map([['main', 'origin']])
  assert.deepEqual(names([local('main', true), remote('origin/main'), remote('fork/main')], { upstream }), ['origin & main', 'fork/main'])
  // an upstream on another commit stays apart
  assert.deepEqual(names([local('main'), remote('fork/main')], { upstream }), ['main', 'fork/main'])
  // without an upstream of the same name (not in the map), nothing merges
  assert.deepEqual(names([local('x'), remote('origin/feature/x')]), ['x', 'origin/feature/x'])
})

test('a remote whose name contains a slash merges too', () => {
  const upstream = new Map([['main', 'my/remote']])
  assert.deepEqual(names([local('main'), remote('my/remote/main')], { upstream }), ['my/remote & main'])
})

test('compact: one label per kind, the first standing for the others', () => {
  const upstream = new Map([['main', 'origin']])
  const refs = [tag('v1'), tag('v2'), remote('origin/x'), remote('origin/main'), local('qqq'), local('main', true)]
  assert.deepEqual(names(refs, { upstream, compact: true }), ['origin & main +1', 'origin/x', 'v1 +1'])
  const [first] = rowLabels(refs, { upstream, tags: true, compact: true })
  assert.equal(first.current, true)
  assert.equal(first.name, 'main')
  assert.equal(first.remote, 'origin')
  assert.deepEqual(first.more.map(labelText), ['qqq'])
})

test('a label stands for its name, its folded upstream and (compact) the rest of its group', () => {
  const upstream = new Map([['main', 'origin']])
  const refs = [remote('origin/main'), local('main', true), local('qqq'), tag('v1')]
  const [loc, v1] = rowLabels(refs, { upstream, tags: true, compact: true })
  assert.deepEqual(labelRefs(loc), [
    { name: 'main', kind: 'local' },
    { name: 'origin/main', kind: 'remote' },
    { name: 'qqq', kind: 'local' },
  ])
  assert.deepEqual(labelRefs(v1), [{ name: 'v1', kind: 'tag' }])
  // not compact: a plain label stands for itself only
  const [x] = rowLabels([remote('fork/x')], { upstream, tags: true, compact: false })
  assert.deepEqual(labelRefs(x), [{ name: 'fork/x', kind: 'remote' }])
})
