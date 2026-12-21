import { test } from 'node:test'
import assert from 'node:assert/strict'
import { layoutGraph, newGraphState, MAIN, LOCAL_MAIN, MAX_PASS_LANES, type GraphRow } from '../src/lib/graph.ts'
import type { Commit } from '../src/lib/api.ts'

const commit = (hash: string, parents: string[], inMain = false): Commit => ({
  hash,
  parents,
  author: '',
  time: 0,
  refs: [],
  subject: hash,
  inMain,
  protected: false,
  mainUnpushed: false,
})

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
  assert.deepEqual(
    rows.map((r) => r.col),
    [0, 0, 0],
  )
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

test('commits on a local main branch only have their own color, above the pushed ones', () => {
  // f: a feature commit; l: on local main only (not pushed); p: on the remote's main
  const local = { ...commit('l', ['p'], true), mainUnpushed: true }
  const rows = layoutGraph([commit('f', ['l']), local, { ...commit('p', [], true), protected: true }])
  assert.equal(rows[1].color, LOCAL_MAIN)
  assert.equal(rows[1].outgoing[0].color, LOCAL_MAIN, 'the line down to the pushed commit')
  assert.equal(rows[2].color, MAIN)
})

test('random histories: lanes connect, and two pages lay out like one', () => {
  let seed = 7
  const rnd = (n: number) => (seed = (seed * 1103515245 + 12345) % 2 ** 31) % n
  for (let round = 0; round < 300; round++) {
    // oldest first, each commit with 1-3 earlier parents (or none), then newest first like git log --topo-order
    const n = 2 + rnd(30)
    const made: Commit[] = []
    for (let i = 0; i < n; i++) {
      const parents = i === 0 ? [] : [...new Set(Array.from({ length: 1 + (rnd(4) === 0 ? 1 + rnd(2) : 0) }, () => `c${rnd(i)}`))]
      made.push(commit(`c${i}`, parents))
    }
    // main is a commit and its ancestors; the remote's (protected) main an ancestor of it and its
    // ancestors, or none (a repository without protected branches): what's between is unpushed
    const byHash = new Map(made.map((c) => [c.hash, c]))
    const ancestors = (h: string, seen = new Set<string>()): Set<string> => {
      if (!seen.has(h)) {
        seen.add(h)
        for (const p of byHash.get(h)!.parents) ancestors(p, seen)
      }
      return seen
    }
    const mainTip = `c${rnd(n)}`
    const main = ancestors(mainTip)
    const pushedTip = rnd(3) ? [...main][rnd(main.size)] : null
    const pushed = pushedTip ? ancestors(pushedTip) : new Set<string>()
    for (const c of made) {
      c.inMain = main.has(c.hash)
      c.protected = pushed.has(c.hash)
      c.mainUnpushed = !!pushedTip && c.inMain && !c.protected
    }
    const commits = made.reverse()
    const whole = layoutGraph(commits)
    assertConnected(whole)
    whole.forEach((row, i) => {
      const c = commits[i]
      if (c.inMain) assert.equal(row.color, c.mainUnpushed ? LOCAL_MAIN : MAIN, `round ${round}, ${c.hash}`)
      // below a pushed commit everything is pushed: no unpushed line leaves it
      if (row.color === MAIN)
        assert.ok(
          row.outgoing.every((o) => o.color === MAIN),
          `round ${round}, ${c.hash}`,
        )
    })
    const cut = 1 + rnd(commits.length - 1)
    const state = newGraphState()
    const paged = [...layoutGraph(commits.slice(0, cut), state), ...layoutGraph(commits.slice(cut), state)]
    assert.deepEqual(paged, whole, `round ${round}, cut at ${cut}`)

    // with the main line pinned: still connected, the tip and its first parents in lane 0 and
    // nothing else there, and two pages again like one
    const pinned = layoutGraph(commits, newGraphState(mainTip))
    assertConnected(pinned)
    const line = new Set<string>()
    for (let h: string | undefined = mainTip; h; h = byHash.get(h)!.parents[0]) line.add(h)
    pinned.forEach((row, i) => assert.equal(row.col === 0, line.has(commits[i].hash), `round ${round}, ${commits[i].hash}`))
    const pinnedState = newGraphState(mainTip)
    const pinnedPaged = [...layoutGraph(commits.slice(0, cut), pinnedState), ...layoutGraph(commits.slice(cut), pinnedState)]
    assert.deepEqual(pinnedPaged, pinned, `round ${round}, pinned, cut at ${cut}`)
  }
})

test('the main line keeps the first lane when a branch has newer commits', () => {
  // f2, f1: a feature branch newer than main's tip m2; m1 is main's previous commit
  const rows = layoutGraph([commit('f2', ['f1']), commit('m2', ['m1']), commit('f1', ['m1']), commit('m1', [])], newGraphState('m2'))
  assert.deepEqual(
    rows.map((r) => r.col),
    [1, 0, 1, 0],
  )
  assert.equal(rows[0].incoming.length, 0)
  assertConnected(rows)
  // without pinning the feature branch, being newest, takes the first lane
  assert.deepEqual(
    layoutGraph([commit('f2', ['f1']), commit('m2', ['m1']), commit('f1', ['m1']), commit('m1', [])]).map((r) => r.col),
    [0, 1, 0, 0],
  )
})

test('lanes past MAX_PASS_LANES keep no straight-through lines', () => {
  // a merge of 100 branches: 100 lanes pass the rows below it
  const tips = Array.from({ length: 100 }, (_, i) => `b${i}`)
  const rows = layoutGraph([commit('m', tips), ...tips.map((t) => commit(t, []))])
  assert.ok(rows[1].width >= 100)
  assert.equal(rows[1].passes.length, MAX_PASS_LANES - 1)
  assert.ok(rows[1].passes.every((p) => p.from < MAX_PASS_LANES))
})
