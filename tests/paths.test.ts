import { test } from 'node:test'
import assert from 'node:assert/strict'
import { fileTree, inDir } from '../src/lib/filetree.ts'
import { splitPath, maybeChanged, sourceRoot, jvmReference, deletableUpstream, resolvePath } from '../src/lib/ui.ts'

const rows = (paths: string[], collapsed: string[] = []) =>
  fileTree(
    paths,
    (p) => p,
    (k) => collapsed.includes(k),
  ).map((r) => (r.kind === 'dir' ? `${'  '.repeat(r.depth)}${r.name}/ (${r.count})` : `${'  '.repeat(r.depth)}${r.item}`))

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
  assert.deepEqual(
    inDir(['a/b', 'a/c/d', 'ab/e', 'a'], (p) => p, 'a'),
    ['a/b', 'a/c/d'],
  )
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

test('Copy Path/Reference: source root, reference', () => {
  assert.equal(sourceRoot('src/main/java/com/acme/Foo.java'), 'src/main/java')
  assert.equal(sourceRoot('src/test/resources/app.yml'), 'src/test/resources')
  assert.equal(sourceRoot('src/main/res/layout/main.xml'), 'src/main/res')
  assert.equal(sourceRoot('src/main/java'), null)
  assert.equal(sourceRoot('src/lib/ui.ts'), null)
  assert.equal(sourceRoot('pom.xml'), null)
  assert.equal(jvmReference('src/main/java/com/acme/Foo.java'), 'com.acme.Foo')
  assert.equal(jvmReference('src/test/kotlin/com/acme/Bar.kt'), null)
  assert.equal(jvmReference('src/test/groovy/com/acme/BarSpec.groovy'), 'com.acme.BarSpec')
  assert.equal(jvmReference('src/main/java/Top.java'), 'Top')
  assert.equal(jvmReference('src/main/java/com/acme/package-info.java'), 'com.acme')
  assert.equal(jvmReference('src/main/resources/scripts/Job.groovy'), null)
  assert.equal(jvmReference('src/main/java/com/acme/app.yml'), null)
  assert.equal(jvmReference('lib/Foo.java'), null)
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

test('resolvePath: a typed worktree folder is taken from the repository, as git -C does', () => {
  assert.equal(resolvePath('/src/app', '../app-feature'), '/src/app-feature')
  assert.equal(resolvePath('/src/app', './wt/../x'), '/src/app/x')
  assert.equal(resolvePath('/src/app', '/tmp/wt'), '/tmp/wt')
  assert.equal(resolvePath('C:\\src\\app', '..\\app-wt'), 'C:\\src\\app-wt')
  assert.equal(resolvePath('C:\\src\\app', 'D:\\wt'), 'D:\\wt')
})
