import { test } from 'node:test'
import assert from 'node:assert/strict'
import { folderRows } from '../src/lib/branchFolders.ts'

const show = (rows: ReturnType<typeof folderRows<string>>) =>
  rows.map((r) => '  '.repeat(r.depth) + (r.kind === 'dir' ? `${r.name}/ ${r.count}${r.open ? '' : ' (closed)'}` : r.name))

test('branches go into folders by "/", folders first, closed folders hide their branches', () => {
  const names = ['master', 'fix/login', 'backup/test-1216', 'feature/ui/menu', 'fix/logout', 'V9.0-3', 'feature/api']
  const open = new Set(['fix', 'feature', 'feature/ui'])
  const rows = folderRows(
    names,
    (n) => n,
    (p) => open.has(p),
  )
  assert.deepEqual(show(rows), [
    'backup/ 1 (closed)',
    'feature/ 2',
    '  ui/ 1',
    '    menu',
    '  api',
    'fix/ 2',
    '  login',
    '  logout',
    'master',
    'V9.0-3',
  ])
  // the leaves keep the branch they stand for
  const menu = rows.find((r) => r.kind === 'leaf' && r.name === 'menu')
  assert.ok(menu && menu.kind === 'leaf' && menu.item === 'feature/ui/menu')
  // a remote's branches are grouped by their name without the remote
  const remote = folderRows(
    ['origin/fix/a', 'origin/main'],
    (n) => n.slice('origin/'.length),
    () => true,
  )
  assert.deepEqual(show(remote), ['fix/ 1', '  a', 'main'])
})
