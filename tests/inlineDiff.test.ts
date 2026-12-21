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
  assert.deepEqual(
    d.map((x) => x.kind),
    [null, 'add', null, 'del'],
  )
  assert.ok(d.every((x) => x.segs === null))
})

test('a deleted line followed by an added one is a modification with word highlights', () => {
  const d = decos(['-', 'const total = price * qty'], ['+', 'const total = price * quantity'])
  assert.deepEqual(
    d.map((x) => x.kind),
    ['mod', 'mod'],
  )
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
  assert.deepEqual(
    h.decos.map((x) => x.kind),
    ['mod', 'add', 'mod'],
  )
  assert.deepEqual(changed(h.decos[2]), ['mod:y'])
  assert.deepEqual(h.rows, [
    [null, 1],
    [0, 2],
  ]) // side by side, the pair shares a row
})

test('a completely rewritten line has no word highlights', () => {
  const d = decos(['-', 'alpha beta'], ['+', 'gamma delta'])
  assert.deepEqual(
    d.map((x) => x.kind),
    ['mod', 'mod'],
  )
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
  assert.deepEqual(h.rows, [
    [0, 0],
    [1, null],
  ])
})

test('continuous scripts (Chinese, Japanese…) are compared a character at a time', () => {
  const d = decos(['-', '计算期间他人已落仓/改单'], ['+', '计算期间他人已落仓/改商品/改地址'])
  assert.deepEqual(changed(d[0]), ['mod:单'])
  assert.deepEqual(changed(d[1]), ['mod:商品/改地址'])
  // a single character in common between two rewritten phrases is not a match
  assert.deepEqual(changed(decos(['-', 'x 甲乙的丙丁 y'], ['+', 'x 戊己的庚辛 y'])[1]), ['mod:戊己的庚辛'])
})

test('text moved to the next line of a modified block still matches', () => {
  const d = decos(
    ['-', ' * anchor is the CAS, the snapshot may be stale: in a race (someone changed the order)'],
    ['-', ' * compute runs once more, never writes wrong data.'],
    ['+', ' * anchor is the CAS, see PlanInputs, the snapshot may be stale:'],
    ['+', ' * in a race (someone changed the items) compute runs once more.'],
    ['+', ' * a line of its own'],
  )
  assert.deepEqual(
    d.map((x) => x.kind),
    ['mod', 'mod', 'mod', 'mod', 'add'],
  )
  assert.deepEqual(changed(d[0]), ['mod:order'])
  assert.deepEqual(changed(d[1]), ['del:, never writes wrong data'])
  assert.deepEqual(changed(d[2]), ['add:see PlanInputs, '])
  assert.deepEqual(changed(d[3]), ['mod:items'])
  // the comment leader of a continuation line is never a change
  assert.ok(d[3].segs![0].t.startsWith(' * ') && !d[3].segs![0].k)
  assert.equal(d[4].segs, null)
})

test('replaced, inserted and deleted words in a modified line keep their kind', () => {
  const d = decos(['-', 'call(a, b) // old note'], ['+', 'call(a, x, b)'])
  assert.deepEqual(changed(d[0]), ['del: // old note'])
  assert.deepEqual(changed(d[1]), ['add:x, '])
})

test('a changed comment leader or indentation shows on every line of a block', () => {
  const d = decos(['-', 'foo();'], ['-', 'bar();'], ['+', '// foo();'], ['+', '// bar();'])
  assert.deepEqual(changed(d[2]), ['add:// '])
  assert.deepEqual(changed(d[3]), ['add:// '])
  assert.deepEqual(changed(decos(['-', 'a = 1;'], ['-', '*p = 2;'], ['+', 'a = 3;'], ['+', 'p = 2;'])[1]), ['del:*'])
})

test('a word moved to the next line is not a change', () => {
  const d = decos(['-', 'foo bar'], ['-', 'baz qux'], ['+', 'foo'], ['+', 'bar baz qux'])
  assert.deepEqual(d.map(changed), [[], [], [], []])
})

test('highlights keep Thai vowels with their consonant', () => {
  const d = decos(['-', 'กำไร ดี'], ['+', 'กาไร ดี'])
  assert.ok((d[0].segs ?? []).every((s) => s.t !== 'ำ'))
})

test('a block too long to diff as one is diffed pair by pair, an over-long line not at all', () => {
  const words = (n: number, w: string) => Array.from({ length: n }, (_, i) => `${w}${i}`).join(' ')
  const ls: [K, string][] = []
  for (let i = 0; i < 12; i++) ls.push(['-', `${words(40, 'w')} old${i}`])
  for (let i = 0; i < 12; i++) ls.push(['+', `${words(40, 'w')} new${i}`])
  const d = decos(...ls)
  assert.deepEqual(changed(d[0]), ['mod:old0'])
  assert.deepEqual(changed(d[23]), ['mod:new11'])
  const long = decos(['-', `${words(300, 'x')} a`], ['+', `${words(300, 'x')} b`])
  assert.deepEqual(
    long.map((x) => [x.kind, x.segs]),
    [
      ['mod', null],
      ['mod', null],
    ],
  )
})

test('an added comment marker or a removed indent is inserted / deleted, not replaced', () => {
  const d = decos(['-', '  foo();'], ['-', '  bar();'], ['+', '  // foo();'], ['+', '  // bar();'])
  assert.deepEqual(changed(d[2]), ['add:// '])
  assert.deepEqual(changed(d[3]), ['add:// '])
  assert.deepEqual(changed(d[0]), [])
  const i = decos(['-', '    foo(a)'], ['+', '  foo(a)'])
  assert.deepEqual([changed(i[0]), changed(i[1])], [['del:  '], []])
})

test('two insertions around an unchanged character stay insertions', () => {
  const d = decos(['-', '甲乙 x'], ['+', '丙甲丁乙 x'])
  assert.deepEqual(changed(d[0]), [])
  assert.deepEqual(changed(d[1]), ['add:丙', 'add:丁'])
})
