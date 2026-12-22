import { test } from 'node:test'
import assert from 'node:assert/strict'
import { colorDiff, grammarOf, loadGrammar, paint } from '../src/lib/highlight.ts'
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
    { k: null, runs: [{ t: 'ret', c: 'kw' }] },
    { k: 'mod', runs: [{ t: 'urn ', c: null }] },
    { k: null, runs: [{ t: 'a', c: null }] },
  ])
  assert.deepEqual(paint('other text', null, runs), [{ k: null, runs: [{ t: 'other text', c: null }] }])
})
