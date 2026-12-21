import { test } from 'node:test'
import assert from 'node:assert/strict'
import { splitPath, resolvePath, worktreeHidden } from '../src/lib/paths.ts'

test('splitPath', () => {
  assert.deepEqual(splitPath('a.txt'), { dir: '', name: 'a.txt' })
  assert.deepEqual(splitPath('src/lib/a.ts'), { dir: 'src/lib', name: 'a.ts' })
  assert.deepEqual(splitPath('sub/'), { dir: '', name: 'sub/' })
  assert.deepEqual(splitPath('vendor/sub/'), { dir: 'vendor', name: 'sub/' })
})

test('resolvePath: a typed worktree folder is taken from the repository, as git -C does', () => {
  assert.equal(resolvePath('/src/app', '../app-feature'), '/src/app-feature')
  assert.equal(resolvePath('/src/app', './wt/../x'), '/src/app/x')
  assert.equal(resolvePath('/src/app', '/tmp/wt'), '/tmp/wt')
  assert.equal(resolvePath('C:\\src\\app', '..\\app-wt'), 'C:\\src\\app-wt')
  assert.equal(resolvePath('C:\\src\\app', 'D:\\wt'), 'D:\\wt')
})

test('worktreeHidden: a path hides that folder and below, a bare name a folder of that name anywhere', () => {
  const hidden = '/work/tmp\nbuild'
  assert.equal(worktreeHidden('/work/tmp', hidden), true)
  assert.equal(worktreeHidden('/work/tmp/app-x', hidden), true)
  assert.equal(worktreeHidden('/work/tmpx/app', hidden), false, 'a/b must not match a/bc')
  assert.equal(worktreeHidden('/src/build/app-x', hidden), true)
  assert.equal(worktreeHidden('/src/builder/app-x', hidden), false)
  assert.equal(worktreeHidden('/src/app-x', hidden), false)
})

test('worktreeHidden: Windows separators, trailing separators, spaces and blank lines', () => {
  assert.equal(worktreeHidden('C:\\work\\tmp\\app', 'C:/work/tmp/'), true)
  assert.equal(worktreeHidden('C:/work/tmp/app', '  C:\\work\\tmp\\  '), true)
  assert.equal(worktreeHidden('/src/app', '\n  \n'), false, 'a blank line hides nothing')
  assert.equal(worktreeHidden('/src/app', ''), false)
  assert.equal(worktreeHidden('/src/build/app', 'tmp\r\nbuild\r\n'), true, 'Windows line ends')
})
