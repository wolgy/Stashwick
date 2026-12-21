import { test } from 'node:test'
import assert from 'node:assert/strict'
import { rowLabels, labelText, labelRefs, labelsTip, stackOf } from '../src/lib/refLabels.ts'
import type { RefLabel } from '../src/lib/api.ts'

const local = (name: string, current = false): RefLabel => ({ name, kind: 'local', current })
const remote = (name: string): RefLabel => ({ name, kind: 'remote', current: false })
const tag = (name: string): RefLabel => ({ name, kind: 'tag', current: false })
const none = new Map<string, string>()
const names = (refs: RefLabel[], opts: Partial<Parameters<typeof rowLabels>[1]> = {}) =>
  rowLabels(refs, { upstream: none, tags: true, compact: false, ...opts }).map(
    (l) => labelText(l) + (l.more.length ? ` +${l.more.length}` : ''),
  )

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
  // the upstream on another commit: another remote's branch of the same name takes its place
  assert.deepEqual(names([local('main'), remote('fork/main')], { upstream }), ['fork & main'])
  // only the same name merges: `x` and `origin/feature/x` stay apart
  assert.deepEqual(names([local('x'), remote('origin/feature/x')]), ['x', 'origin/feature/x'])
})

test('a local branch and a remote branch of the same name merge without tracking (as IntelliJ IDEA)', () => {
  // V9.0-3 tracks nothing, origin/V9.0-3 is on the same commit
  assert.deepEqual(names([local('V9.0-3'), remote('origin/V9.0-3')]), ['origin & V9.0-3'])
  // the upstream's remote wins over another remote's branch of the same name
  assert.deepEqual(names([local('main'), remote('fork/main'), remote('origin/main')], { upstream: new Map([['main', 'origin']]) }), [
    'origin & main',
    'fork/main',
  ])
})

test('a remote whose name contains a slash merges too', () => {
  const remoteOf = new Map([['my/remote/main', 'my/remote']])
  assert.deepEqual(names([local('main'), remote('my/remote/main')], { remoteOf }), ['my/remote & main'])
})

test('compact: one label per row, the first standing for all the others', () => {
  const upstream = new Map([['main', 'origin']])
  const refs = [tag('v1'), tag('v2'), remote('origin/x'), remote('origin/main'), local('qqq'), local('main', true)]
  assert.deepEqual(names(refs, { upstream, compact: true }), ['origin & main +4'])
  const [first] = rowLabels(refs, { upstream, tags: true, compact: true })
  assert.equal(first.current, true)
  assert.equal(first.remote, 'origin')
  assert.deepEqual(first.more.map(labelText), ['qqq', 'origin/x', 'v1', 'v2'])
})

test('a label stands for its name, its folded remote branch and (compact) the rest of the row', () => {
  const upstream = new Map([['main', 'origin']])
  const refs = [remote('origin/main'), local('main', true), local('qqq'), tag('v1')]
  const [only] = rowLabels(refs, { upstream, tags: true, compact: true })
  assert.deepEqual(labelRefs(only), [
    { name: 'main', kind: 'local' },
    { name: 'origin/main', kind: 'remote' },
    { name: 'qqq', kind: 'local' },
    { name: 'v1', kind: 'tag' },
  ])
  // not compact: a plain label stands for itself only
  const [x] = rowLabels([remote('fork/x')], { upstream, tags: true, compact: false })
  assert.deepEqual(labelRefs(x), [{ name: 'fork/x', kind: 'remote' }])
})

test('the labels tooltip lists every branch and tag of the row, one line per group, compact or not', () => {
  const refs = [local('main', true), remote('origin/main'), local('dev'), remote('fork/x'), tag('v1'), tag('v2')]
  const opts = { upstream: new Map([['main', 'origin']]), tags: true }
  const tip = 'origin & main, dev\nfork/x\nv1, v2'
  assert.equal(labelsTip(rowLabels(refs, { ...opts, compact: false })), tip)
  assert.equal(labelsTip(rowLabels(refs, { ...opts, compact: true })), tip)
})

test("a label's tag icons stack the current branch in front, then local, remote, tag", () => {
  const [main] = rowLabels([local('main', true), remote('origin/main'), tag('v1')], { upstream: none, tags: true, compact: true })
  assert.deepEqual(stackOf(labelRefs(main), main.current), [
    { kind: 'local', current: true },
    { kind: 'remote', current: false },
    { kind: 'tag', current: false },
  ])
  // not current: by kind only
  assert.deepEqual(
    stackOf([{ kind: 'tag' }, { kind: 'remote' }, { kind: 'local' }], false).map((x) => x.kind),
    ['local', 'remote', 'tag'],
  )
})
