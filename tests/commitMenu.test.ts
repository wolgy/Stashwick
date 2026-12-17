import { test } from 'node:test'
import assert from 'node:assert/strict'
import { commitMenuRefs, nestIfMore } from '../src/lib/commitMenu.ts'
import type { RefLabel } from '../src/lib/bindings/RefLabel.ts'

const ref = (name: string, kind: RefLabel['kind'], current = false): RefLabel => ({ name, kind, current })
const names = (rs: RefLabel[]) => rs.map((r) => r.name)

test('the current branch and HEAD get no submenu; local branches come before remote ones', () => {
  const { branches, tags } = commitMenuRefs([
    ref('HEAD', 'head', true),
    ref('main', 'local', true),
    ref('origin/main', 'remote'),
    ref('v1', 'tag'),
    ref('feature', 'local'),
  ])
  assert.deepEqual(names(branches), ['feature', 'origin/main'])
  assert.deepEqual(names(tags), ['v1'])
})

test('a commit with only the current branch has no branch submenus', () => {
  assert.deepEqual(commitMenuRefs([ref('main', 'local', true)]).branches, [])
})

test('more items than the limit go into one group', () => {
  const group = (all: string[]) => `group(${all.join(',')})`
  assert.deepEqual(nestIfMore(['a', 'b'], 2, group), ['a', 'b'])
  assert.deepEqual(nestIfMore(['a', 'b', 'c'], 2, group), ['group(a,b,c)'])
  assert.deepEqual(nestIfMore(['v1'], 1, group), ['v1'])
  assert.deepEqual(nestIfMore(['v1', 'v2'], 1, group), ['group(v1,v2)'])
  assert.deepEqual(nestIfMore([], 1, group), [])
})
