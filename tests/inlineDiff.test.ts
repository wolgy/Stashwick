import { test } from 'node:test'
import assert from 'node:assert/strict'
import { decorateHunk, type LineDeco } from '../src/lib/inlineDiff.ts'

type K = ' ' | '+' | '-' | '\\'
const L = (kind: K, text: string) => ({ kind, text })
const decos = (...ls: [K, string][]) => decorateHunk(ls.map(([k, t]) => L(k, t))).decos
const kinds = (...ls: [K, string][]) => decos(...ls).map((x) => x.kind)
const changed = (d: LineDeco) => (d.segs ?? []).filter((s) => s.k).map((s) => `${s.k}:${s.t}`)

test('lines only added or only deleted keep their kind', () => {
  const d = decos([' ', 'a'], ['+', 'b'], [' ', 'c'], ['-', 'd'])
  assert.deepEqual(d.map((x) => x.kind), [null, 'add', null, 'del'])
  assert.ok(d.every((x) => x.segs === null))
})

test('a deleted line followed by an added one is a modification with word highlights', () => {
  const d = decos(['-', 'const total = price * qty'], ['+', 'const total = price * quantity'])
  assert.deepEqual(d.map((x) => x.kind), ['mod', 'mod'])
  assert.deepEqual(changed(d[0]), ['mod:qty'])
  assert.deepEqual(changed(d[1]), ['mod:quantity'])
})

test('inserted and deleted words inside a modified line', () => {
  const d = decos(['-', 'foo(a, b)'], ['+', 'foo(a, b, c)'])
  assert.deepEqual(changed(d[0]), [])
  assert.deepEqual(changed(d[1]), ['add:, c'])
  assert.deepEqual(changed(decos(['-', 'return x + 1'], ['+', 'return x'])[0]), ['del: + 1'])
})

test('whole lines inserted or deleted around a changed line keep their own kind', () => {
  assert.deepEqual(kinds(['-', 'let a = 1;'], ['+', 'let a = 2;'], ['+', 'console.log(something);']), ['mod', 'mod', 'add'])
  assert.deepEqual(kinds(['-', 'let a = 1;'], ['-', 'gone();'], ['+', 'let a = 2;']), ['mod', 'del', 'mod'])
  assert.deepEqual(kinds(['-', 'gone()'], ['-', 'call(x)'], ['+', 'call(y)']), ['del', 'mod', 'mod'])
  assert.deepEqual(kinds(['-', 'a = 1'], ['+', 'a = 2'], ['+', '']), ['mod', 'mod', 'add'])
  assert.deepEqual(kinds(['-', 'x = 1'], ['+', 'uniq zzz'], ['+', 'Q = 1 // c']), ['mod', 'add', 'mod'])
})

test('an inserted line before an indented changed line', () => {
  const h = decorateHunk([L('-', '  call(x)'), L('+', '  prepare()'), L('+', '  call(y)')])
  assert.deepEqual(h.decos.map((x) => x.kind), ['mod', 'add', 'mod'])
  assert.deepEqual(changed(h.decos[2]), ['mod:y'])
  assert.deepEqual(h.rows, [[null, 1], [0, 2]]) // side by side, the pair shares a row
})

test('a completely rewritten line has no word highlights', () => {
  const d = decos(['-', 'alpha beta'], ['+', 'gamma delta'])
  assert.deepEqual(d.map((x) => x.kind), ['mod', 'mod'])
  assert.ok(d.every((x) => x.segs === null))
})

test('punctuation islands between changes are merged', () => {
  assert.deepEqual(changed(decos(['-', 'x = foo(a)'], ['+', 'x = bar(b)'])[1]), ['mod:bar(b'])
})

test('highlights keep combining marks with their letter', () => {
  assert.deepEqual(changed(decos(['-', 'say café now'], ['+', 'say cafè now'])[1]), ['mod:cafè'])
})

test('segments rebuild the original text', () => {
  const lines = [L('-', '  if (a && b) {'), L('\\', 'No newline at end of file'), L('+', '  if (a || c) {')]
  const h = decorateHunk(lines)
  for (const n of [0, 2]) assert.equal(h.decos[n].segs!.map((s) => s.t).join(''), lines[n].text)
  assert.equal(h.decos[1].kind, null)
  assert.deepEqual(h.rows, [[0, 2]])
})

test('only the first limit lines are decorated', () => {
  const h = decorateHunk([L(' ', 'a'), L('-', 'b'), L('+', 'c')], 2)
  assert.equal(h.decos.length, 2)
  assert.deepEqual(h.rows, [[0, 0], [1, null]])
})
