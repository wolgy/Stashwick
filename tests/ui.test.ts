import { test } from 'node:test'
import assert from 'node:assert/strict'
import { maybeChanged, deletableUpstream } from '../src/lib/ui.ts'

test('maybeChanged: a file or a folder above it, or unknown', () => {
  assert.equal(maybeChanged(null, 'a.txt'), true)
  assert.equal(maybeChanged(['a.txt'], 'a.txt'), true)
  assert.equal(maybeChanged(['src'], 'src/b.txt'), true)
  assert.equal(maybeChanged(['b.txt'], 'a.txt'), false)
  assert.equal(maybeChanged(['src'], 'srcx/b.txt'), false)
  assert.equal(maybeChanged(['old.txt'], 'new.txt', 'old.txt'), true)
  assert.equal(maybeChanged([], 'a.txt', null), false)
})

test("deletableUpstream: only the branch's own copy on the remote, never its base or a protected branch", () => {
  const local = (name: string, upstream: string | null) => ({ kind: 'local' as const, name, upstream, remote: null })
  const remote = (r: string, branch: string, isProtected = false) => ({
    kind: 'remote' as const,
    name: `${r}/${branch}`,
    upstream: null,
    remote: r,
    protected: isProtected,
  })
  const branches = [
    local('feat/x', 'origin/feat/x'),
    local('fix', 'origin/release'), // made from origin/release: it tracks its base
    local('main', 'origin/main'),
    local('gone', 'origin/gone'), // the remote branch is no longer there
    local('lone', null),
    local('y', 'team/a/y'), // a remote named team/a
    remote('origin', 'feat/x'),
    remote('origin', 'release'),
    remote('origin', 'main', true),
    remote('team/a', 'y'),
  ]
  assert.equal(deletableUpstream('feat/x', branches), 'origin/feat/x')
  assert.equal(deletableUpstream('y', branches), 'team/a/y')
  for (const name of ['fix', 'main', 'gone', 'lone', 'nope']) assert.equal(deletableUpstream(name, branches), null, name)
})
