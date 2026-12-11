import { test } from 'node:test'
import assert from 'node:assert/strict'
import { fileTree, inDir } from '../src/lib/filetree.ts'
import { splitPath, maybeChanged } from '../src/lib/ui.ts'

const rows = (paths: string[], collapsed: string[] = []) =>
  fileTree(paths, (p) => p, (k) => collapsed.includes(k)).map((r) => (r.kind === 'dir' ? `${'  '.repeat(r.depth)}${r.name}/ (${r.count})` : `${'  '.repeat(r.depth)}${r.item}`))

test('splitPath', () => {
  assert.deepEqual(splitPath('a.txt'), { dir: '', name: 'a.txt' })
  assert.deepEqual(splitPath('src/lib/a.ts'), { dir: 'src/lib', name: 'a.ts' })
  assert.deepEqual(splitPath('sub/'), { dir: '', name: 'sub/' })
  assert.deepEqual(splitPath('vendor/sub/'), { dir: 'vendor', name: 'sub/' })
})

test('fileTree: folders first, single-child folders merged, natural order', () => {
  assert.deepEqual(rows(['b.txt', 'src/lib/x.ts', 'src/lib/y.ts', 'a10.txt', 'a2.txt']), [
    'src/lib/ (2)',
    '  src/lib/x.ts',
    '  src/lib/y.ts',
    'a2.txt',
    'a10.txt',
    'b.txt',
  ])
})

test('fileTree: a collapsed folder hides its content', () => {
  assert.deepEqual(rows(['d/a', 'd/b', 'e'], ['d']), ['d/ (2)', 'e'])
})

test('fileTree: a nested repository (`sub/`) is listed by its name', () => {
  assert.deepEqual(rows(['sub/', 'vendor/x/']), ['vendor/ (1)', '  vendor/x/', 'sub/'])
})

test('inDir', () => {
  assert.deepEqual(inDir(['a/b', 'a/c/d', 'ab/e', 'a'], (p) => p, 'a'), ['a/b', 'a/c/d'])
})

test('maybeChanged: a file or a folder above it, or unknown', () => {
  assert.equal(maybeChanged(null, 'a.txt'), true)
  assert.equal(maybeChanged(['a.txt'], 'a.txt'), true)
  assert.equal(maybeChanged(['src'], 'src/b.txt'), true)
  assert.equal(maybeChanged(['b.txt'], 'a.txt'), false)
  assert.equal(maybeChanged(['src'], 'srcx/b.txt'), false)
  assert.equal(maybeChanged(['old.txt'], 'new.txt', 'old.txt'), true)
  assert.equal(maybeChanged([], 'a.txt', null), false)
})
