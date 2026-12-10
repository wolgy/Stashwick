import { test } from 'node:test'
import assert from 'node:assert/strict'
import { layoutGraph, newGraphState, MAIN, type GraphRow } from '../src/lib/graph.ts'
import type { Commit } from '../src/lib/api.ts'

const commit = (hash: string, parents: string[], inMain = false): Commit => ({ hash, parents, author: '', time: 0, refs: [], subject: hash, inMain })

/** Lanes leaving each row's bottom are the lanes entering the next row's top. */
function assertConnected(rows: GraphRow[]) {
  for (let i = 0; i + 1 < rows.length; i++) {
    const bottom = new Set([...rows[i].outgoing.map((o) => o.to), ...rows[i].passes.map((p) => p.to)])
    const top = new Set([...rows[i + 1].incoming.map((o) => o.from), ...rows[i + 1].passes.map((p) => p.from)])
    assert.deepEqual([...top].sort(), [...bottom].sort(), `between rows ${i} and ${i + 1}`)
  }
}

test('a linear history stays in the first lane', () => {
  const rows = layoutGraph([commit('c', ['b']), commit('b', ['a']), commit('a', [])])
  assert.deepEqual(rows.map((r) => r.col), [0, 0, 0])
  assertConnected(rows)
})

test('a merge opens a lane for the second parent and closes it at the fork', () => {
  // m merges f into main; f and b both come from a
  const rows = layoutGraph([commit('m', ['b', 'f']), commit('f', ['a']), commit('b', ['a']), commit('a', [])])
  assert.equal(rows[0].outgoing.length, 2)
  assert.equal(rows[1].col, 1)
  assert.equal(rows[3].incoming.length, 2, 'both lines join at a')
  assert.equal(rows[3].width, 2)
  assertConnected(rows)
})

test('commits in main and everything below them are MAIN coloured', () => {
  const rows = layoutGraph([commit('f', ['a']), commit('a', [], true)])
  assert.notEqual(rows[0].color, MAIN)
  assert.equal(rows[1].color, MAIN)
})

test('random histories: lanes connect, and two pages lay out like one', () => {
  let seed = 7
  const rnd = (n: number) => ((seed = (seed * 1103515245 + 12345) % 2 ** 31) % n)
  for (let round = 0; round < 300; round++) {
    // oldest first, each commit with 1-3 earlier parents (or none), then newest first like git log --topo-order
    const n = 2 + rnd(30)
    const made: Commit[] = []
    for (let i = 0; i < n; i++) {
      const parents = i === 0 ? [] : [...new Set(Array.from({ length: 1 + (rnd(4) === 0 ? 1 + rnd(2) : 0) }, () => `c${rnd(i)}`))]
      made.push(commit(`c${i}`, parents))
    }
    const commits = made.reverse()
    const whole = layoutGraph(commits)
    assertConnected(whole)
    const cut = 1 + rnd(commits.length - 1)
    const state = newGraphState()
    const paged = [...layoutGraph(commits.slice(0, cut), state), ...layoutGraph(commits.slice(cut), state)]
    assert.deepEqual(paged, whole, `round ${round}, cut at ${cut}`)
  }
})
