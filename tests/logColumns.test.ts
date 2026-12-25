import { test } from 'node:test'
import assert from 'node:assert/strict'
import { fitColumn, fitLayout, graphWidth, dragWidth, COL_DEFAULT, COL_MAX, COL_MIN, GRAPH_MAX_W, LANE } from '../src/lib/logColumns.ts'

test('a column fits its content within its bounds', () => {
  assert.equal(fitColumn('author', 0), COL_DEFAULT.author)
  assert.equal(fitColumn('author', 100), 106)
  assert.equal(fitColumn('hash', 10), COL_MIN)
  assert.equal(fitColumn('author', 5000), COL_MAX.author)
  // a dragged width is held only to its own bounds
  assert.equal(dragWidth(300, -200), 500)
  assert.equal(dragWidth(300, -1000), 600)
  assert.equal(dragWidth(100, 1000), COL_MIN)
})

test('the graph is as wide as its lanes, up to a cap; filtered it is one dot wide', () => {
  const rows = (...widths: number[]) => widths.map((width) => ({ width }))
  assert.equal(graphWidth(rows(1, 3, 2), false), 3 * LANE + 8)
  assert.equal(graphWidth(rows(), false), LANE + 8)
  assert.equal(graphWidth(rows(500), false), GRAPH_MAX_W)
  assert.equal(graphWidth(rows(3), true), 18)
  // only the first rows count: a wide stretch far down doesn't widen the column
  assert.equal(graphWidth([...rows(...Array(2000).fill(2)), ...rows(9)], false), 2 * LANE + 8)
})

test('the panel is shared so nothing overlaps', () => {
  const want = { author: 130, date: 140, hash: 70 }
  // not measured yet: everything as wanted
  assert.deepEqual(fitLayout(0, 120, want), { graph: 120, cols: want })
  // room for all
  assert.deepEqual(fitLayout(1200, 120, want), { graph: 120, cols: want })
  // narrow: the subject keeps a quarter of the panel, the graph takes at most 40% of the rest, the author
  // shrinks before the date and the hash keeps its width (a cut one is no use)
  const narrow = fitLayout(560, 260, want)
  const room = 560 - 38 - 140
  assert.equal(narrow.graph, Math.floor(room * 0.4))
  assert.ok(narrow.cols.author < want.author && narrow.cols.author < narrow.cols.date)
  assert.equal(narrow.cols.hash, want.hash)
  assert.ok(narrow.graph + narrow.cols.author + narrow.cols.date + narrow.cols.hash <= room)
  // a little too narrow: only the author gives way
  const { author, date } = fitLayout(540, 60, want).cols
  assert.ok(author < want.author && author >= 80)
  assert.equal(date, want.date)
  // a hash dragged wide gives that back before the others shrink
  assert.deepEqual(fitLayout(600, 60, { ...want, hash: 400 }).cols, { ...want, hash: 600 - 38 - 150 - 60 - 270 })
  assert.equal(fitLayout(560, 260, { ...want, hash: 400 }).cols.hash, 70)
  // narrower still: the hash is left out
  assert.equal(fitLayout(519, 260, want).cols.hash, 0)
  // very narrow: the author and the date keep a sliver, the graph its minimum
  const tiny = fitLayout(100, 260, want)
  assert.equal(tiny.graph, 40)
  assert.deepEqual(tiny.cols, { author: 24, date: 24, hash: 0 })
})
