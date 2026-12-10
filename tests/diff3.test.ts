import { test } from 'node:test'
import assert from 'node:assert/strict'
import { merge3, buildResult, type Chunk } from '../src/lib/diff3.ts'

const conflicts = (cs: Chunk[]) => cs.filter((c) => c.kind === 'conflict')

test('a change on one side only merges cleanly', () => {
  const base = 'a\nb\nc\n'
  assert.equal(buildResult(merge3(base, 'a\nB\nc\n', base)), 'a\nB\nc\n')
  assert.equal(buildResult(merge3(base, base, 'a\nb\nC\n')), 'a\nb\nC\n')
  assert.equal(buildResult(merge3(base, 'A\nb\nc\n', 'a\nb\nC\n')), 'A\nb\nC\n')
})

test('the same change on both sides is no conflict', () => {
  const cs = merge3('a\nb\nc\n', 'a\nX\nc\n', 'a\nX\nc\n')
  assert.equal(conflicts(cs).length, 0)
  assert.equal(buildResult(cs), 'a\nX\nc\n')
})

test('different changes to the same line conflict, with markers until resolved', () => {
  const cs = merge3('a\nb\nc\n', 'a\nB1\nc\n', 'a\nB2\nc\n')
  assert.equal(conflicts(cs).length, 1)
  assert.equal(buildResult(cs, 'HEAD', 'feature'), 'a\n<<<<<<< HEAD\nB1\n=======\nB2\n>>>>>>> feature\nc\n')
  const c = conflicts(cs)[0] as Extract<Chunk, { kind: 'conflict' }>
  for (const [r, want] of [
    ['ours', 'a\nB1\nc\n'],
    ['theirs', 'a\nB2\nc\n'],
    ['ours+theirs', 'a\nB1\nB2\nc\n'],
    ['theirs+ours', 'a\nB2\nB1\nc\n'],
    ['base', 'a\nb\nc\n'],
  ] as const) {
    c.resolution = r
    assert.equal(buildResult(cs), want, r)
  }
})

test('a missing final newline is kept, and blocks are not glued onto it', () => {
  const cs = merge3('a\nb', 'a\nB1', 'a\nB2')
  const c = conflicts(cs)[0] as Extract<Chunk, { kind: 'conflict' }>
  c.resolution = 'ours'
  assert.equal(buildResult(cs), 'a\nB1')
  c.resolution = 'ours+theirs'
  assert.equal(buildResult(cs), 'a\nB1\nB2')
  c.resolution = null
  assert.equal(buildResult(cs), 'a\n<<<<<<< ours\nB1\n=======\nB2\n>>>>>>> theirs\n')
})

test('empty base: two added files', () => {
  const cs = merge3('', 'x\n', 'y\n')
  assert.equal(conflicts(cs).length, 1)
})

test('a custom resolution without a final newline does not run into the next line', () => {
  const cs = merge3('a\nb\nc\n', 'a\nB1\nc\n', 'a\nB2\nc\n')
  const c = conflicts(cs)[0] as Extract<Chunk, { kind: 'conflict' }>
  c.resolution = 'custom'
  c.custom = 'merged'
  assert.equal(buildResult(cs), 'a\nmerged\nc\n')
  c.custom = 'merged\n'
  assert.equal(buildResult(cs), 'a\nmerged\nc\n')
  c.custom = ''
  assert.equal(buildResult(cs), 'a\nc\n')
})

test('a custom resolution at the end of the file stays as typed', () => {
  const cs = merge3('a\nb\n', 'a\nB1\n', 'a\nB2\n')
  const c = conflicts(cs)[0] as Extract<Chunk, { kind: 'conflict' }>
  c.resolution = 'custom'
  c.custom = 'merged'
  assert.equal(buildResult(cs), 'a\nmerged')
})

test('a CRLF file keeps CRLF in markers, added newlines and typed text', () => {
  const cs = merge3('a\r\nb\r\nc\r\n', 'a\r\nB1\r\nc\r\n', 'a\r\nB2\r\nc\r\n')
  assert.equal(buildResult(cs, 'HEAD', 'x'), 'a\r\n<<<<<<< HEAD\r\nB1\r\n=======\r\nB2\r\n>>>>>>> x\r\nc\r\n')
  const c = conflicts(cs)[0] as Extract<Chunk, { kind: 'conflict' }>
  c.resolution = 'custom'
  c.custom = 'one\ntwo' // a text box gives LF
  assert.equal(buildResult(cs), 'a\r\none\r\ntwo\r\nc\r\n')
})

test('random edits: one-sided and identical changes always merge to the changed side', () => {
  let seed = 42
  const rnd = (n: number) => ((seed = (seed * 1103515245 + 12345) % 2 ** 31) % n)
  const text = (n: number) => Array.from({ length: n }, () => `l${rnd(6)}\n`).join('')
  const edit = (t: string) => {
    const ls = t.split(/(?<=\n)/).filter(Boolean)
    for (let k = rnd(4); k >= 0; k--) {
      const i = rnd(ls.length + 1)
      if (rnd(2)) ls.splice(i, 1)
      else ls.splice(i, 0, `n${rnd(9)}\n`)
    }
    return ls.join('')
  }
  for (let i = 0; i < 500; i++) {
    const base = text(rnd(12))
    const ours = edit(base)
    assert.equal(buildResult(merge3(base, ours, base)), ours, `ours only: ${JSON.stringify([base, ours])}`)
    assert.equal(buildResult(merge3(base, base, ours)), ours, `theirs only: ${JSON.stringify([base, ours])}`)
    const same = merge3(base, ours, ours)
    assert.equal(conflicts(same).length, 0)
    assert.equal(buildResult(same), ours)
  }
})
