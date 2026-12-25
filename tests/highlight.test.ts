import { test } from 'node:test'
import assert from 'node:assert/strict'
import { colorDiff, grammarOf, grammarReady, loadGrammar, paint } from '../src/lib/highlight.ts'
import type { FileDiff } from '../src/lib/bindings/FileDiff.ts'

test('a file is coloured by its name', () => {
  const of = (...names: string[]) => names.map(grammarOf)
  assert.deepEqual(of('a/b.TS', 'x.svelte', 'Cargo.toml', 'docker/Dockerfile.dev', 'Makefile'), [
    'typescript',
    'xml',
    'ini',
    'dockerfile',
    'makefile',
  ])
  assert.deepEqual(of('README', 'a.unknown', 'constructor', 'x.constructor', 'ts'), [null, null, null, null, null])
})

/** a diff of `old` to `new` whose hunk has the last line, and the lines above it in the first gap (or unknown) */
function lastLineChanged(above: string[], old: string, now: string, gaps = true): FileDiff {
  const n = above.length + 1
  const line = { oldStart: n, oldCount: 1, newStart: n, newCount: 1 }
  return {
    header: [],
    binary: false,
    tooLarge: false,
    untracked: false,
    fingerprint: 'x',
    note: null,
    image: null,
    ignoresSpace: false,
    hunks: [
      {
        ...line,
        lines: [
          { kind: '-', text: old, oldNo: n, newNo: null },
          { kind: '+', text: now, oldNo: null, newNo: n },
        ],
      },
    ],
    gaps: gaps
      ? [
          { oldStart: 1, newStart: 1, lines: above },
          { oldStart: n + 1, newStart: n + 1, lines: [] },
        ]
      : null,
  }
}

test('a hunk inside a comment that starts above it is coloured as one; the text stays as it is', async () => {
  await loadGrammar('typescript')
  const d = lastLineChanged(['/* a', 'b'], 'let x = "<&>"', 'let y = `${1}` */ let z')
  const c = colorDiff(d, 'typescript')!
  assert.deepEqual(c.old[3], [{ t: 'let x = "<&>"', c: 'com' }])
  assert.equal(c.new[3]![0].t, 'let y = `${1}` */')
  assert.deepEqual(
    c.new[3]!.slice(1).map((r) => r.c),
    [null, 'kw', null],
  )
  // only the hunk is known: it is coloured on its own
  const own = colorDiff({ ...d, gaps: null }, 'typescript')!
  assert.deepEqual(own.old[3]!.at(0), { t: 'let', c: 'kw' })
  assert.deepEqual(own.old[3]!.at(-1), { t: '"<&>"', c: 'str' })
  assert.equal(colorDiff(lastLineChanged([], 'a', 'x'.repeat(3000)), 'typescript'), null, 'minified')
})

test('whatever a grammar does to line breaks and emoji, each line keeps its own text', async () => {
  for (const g of ['css', 'ruby', 'ini']) await loadGrammar(g)
  const text = (g: string, lines: string[]) =>
    colorDiff(lastLineChanged(lines.slice(0, -1), 'x', lines.at(-1)!), g)!
      .new.slice(1)
      .map((runs) => runs!.map((r) => r.t))
  const css = ['b[data-kind="x"', '  i] { top: 0; }', '.a { top: 1px; }', '.b { top: 2px; }']
  assert.deepEqual(
    text('css', css).map((l) => l.join('')),
    css,
  )
  assert.ok(text('ruby', ['x = ?😀 + 1'])[0].every((t) => !/[\uD800-\uDBFF]$|^[\uDC00-\uDFFF]/.test(t)))
  const start = performance.now()
  text('ini', Array(4000).fill('.ads.example.com'))
  assert.ok(performance.now() - start < 2000, 'not the square of the file')
})

test('a page after a README still has its script coloured', async () => {
  // markdown loads xml without the grammars of scripts and styles
  await loadGrammar('markdown')
  if (!grammarReady('xml')) await loadGrammar('xml')
  const c = colorDiff(lastLineChanged(['<script>'], 'let a', 'const b = 1'), 'xml')!
  assert.deepEqual(c.new[2]![0], { t: 'const', c: 'kw' })
})

test('changed words keep the text colour, the words around them their own', () => {
  const runs = [
    { t: 'return', c: 'kw' as const },
    { t: ' a', c: null },
  ]
  const segs = [
    { t: 'ret', k: null },
    { t: 'urn ', k: 'mod' as const },
    { t: 'a', k: null },
  ]
  assert.deepEqual(paint('return a', segs, runs), [
    { t: 'ret', cls: 's-kw' },
    { t: 'urn ', cls: 'w-mod' },
    { t: 'a', cls: '' },
  ])
  assert.deepEqual(paint('return b', null, runs), [{ t: 'return b', cls: '' }], 'the same length')
  assert.deepEqual(paint('other text', null, runs), [{ t: 'other text', cls: '' }])
})

test('a blob that would hold up the page for seconds is not coloured; one in a string is', async () => {
  await loadGrammar('c')
  const blob = 'a1b2c3d4e5'.repeat(190)
  const diff = (line: string) => lastLineChanged(Array(100).fill(line), 'int a;', 'int b;')
  assert.equal(colorDiff(diff(blob), 'c'), null)
  assert.equal(colorDiff(diff(`'"', '\\"', ${blob} "x"`), 'c'), null, 'a quote in a character starts no string')
  assert.equal(colorDiff(diff(`"${blob}"`), 'c')!.new[1]![0].c, 'str')
})

test('thousands of blank lines in a row do not hold up the page, and the lines after them keep their colours', async () => {
  await loadGrammar('scala')
  const start = performance.now()
  const c = colorDiff(lastLineChanged(['/* a', ...Array(100_000).fill(''), 'b */'], 'val a = 1', 'val b = 1'), 'scala')!
  assert.ok(performance.now() - start < 2000, 'not the square of the blank lines')
  assert.deepEqual(c.new[100_002], [{ t: 'b */', c: 'com' }])
  assert.deepEqual(c.new[100_003]![0], { t: 'val', c: 'kw' })
})
