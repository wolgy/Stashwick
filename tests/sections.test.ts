import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  groupRepos,
  numberedRepos,
  reposIn,
  sectionIdOf,
  placeRepo,
  setSection,
  moveInSection,
  moveSection,
  addSection,
  deleteSection,
  mapRepos,
  foldState,
  setAllFolded,
  dropTarget,
  type ListRow,
  type SectionedWorkspace,
} from '../src/lib/sections.ts'

/** a, b, c, d, e: b and d in section s1 ("One"), e in s2 ("Two") */
const sample = (): SectionedWorkspace => ({
  repos: ['a', 'b', 'c', 'd', 'e'],
  sections: [
    { id: 's1', name: 'One' },
    { id: 's2', name: 'Two' },
  ],
  sectionOf: { b: 's1', d: 's1', e: 's2' },
})
const shape = (ws: SectionedWorkspace) => groupRepos(ws).map((g) => `${g.section?.name ?? '-'}: ${g.repos.join(' ')}`)

test('a workspace without sections is one plain group', () => {
  const ws: SectionedWorkspace = { repos: ['a', 'b'] }
  assert.deepEqual(shape(ws), ['-: a b'])
  assert.deepEqual(numberedRepos(ws), ['a', 'b'])
  assert.equal(sectionIdOf(ws, 'a'), null)
})

test('groupRepos: no section first, then each section in order, also empty ones', () => {
  const ws = sample()
  ws.sections!.push({ id: 's3', name: 'Empty' })
  assert.deepEqual(shape(ws), ['-: a c', 'One: b d', 'Two: e', 'Empty: '])
  // a repository whose section is gone has none
  ws.sectionOf!.c = 'gone'
  assert.equal(sectionIdOf(ws, 'c'), null)
  assert.deepEqual(shape(ws)[0], '-: a c')
})

test('numberedRepos follows the sidebar and leaves folded sections out', () => {
  const ws = sample()
  assert.deepEqual(numberedRepos(ws), ['a', 'c', 'b', 'd', 'e'])
  ws.sections![0].collapsed = true
  assert.deepEqual(numberedRepos(ws), ['a', 'c', 'e'])
})

test('placeRepo moves a repository into a section, before another or at its end', () => {
  const ws = sample()
  assert.equal(placeRepo(ws, 'a', 's1', 'd'), true)
  assert.deepEqual(shape(ws), ['-: c', 'One: b a d', 'Two: e'])
  assert.equal(placeRepo(ws, 'c', 's2', null), true)
  assert.deepEqual(shape(ws), ['-: ', 'One: b a d', 'Two: e c'])
  // back to no section
  assert.equal(placeRepo(ws, 'e', null, null), true)
  assert.deepEqual(shape(ws), ['-: e', 'One: b a d', 'Two: c'])
  assert.equal(ws.sectionOf!.e, undefined)
  // nothing to do
  assert.equal(placeRepo(ws, 'b', 's1', 'a'), false)
  assert.equal(placeRepo(ws, 'b', 's1', 'b'), false)
  assert.equal(placeRepo(ws, 'missing', 's1', null), false)
})

test('placeRepo into an empty section keeps the repository where it is in the list', () => {
  const ws = sample()
  const id = addSection(ws, 'New')
  assert.equal(placeRepo(ws, 'c', id, null), true)
  assert.deepEqual(ws.repos, ['a', 'b', 'c', 'd', 'e'])
  assert.deepEqual(shape(ws), ['-: a', 'One: b d', 'Two: e', 'New: c'])
})

test('a drop lands in the section above the gap, before the repository below it in that section', () => {
  // the sidebar's rows for sample(): a c [One] b d [Two] e
  const rows: ListRow[] = [
    { kind: 'repo', sectionId: null, path: 'a' },
    { kind: 'repo', sectionId: null, path: 'c' },
    { kind: 'section', sectionId: 's1' },
    { kind: 'repo', sectionId: 's1', path: 'b' },
    { kind: 'repo', sectionId: 's1', path: 'd' },
    { kind: 'section', sectionId: 's2' },
    { kind: 'repo', sectionId: 's2', path: 'e' },
  ]
  assert.deepEqual(dropTarget(rows, 0, 4), { sectionId: 's1', before: 'd' })
  // right below a header: the header's section, first in it
  assert.deepEqual(dropTarget(rows, 6, 3), { sectionId: 's1', before: 'b' })
  assert.deepEqual(dropTarget(rows, 0, 6), { sectionId: 's2', before: 'e' })
  // at the very top: no section
  assert.deepEqual(dropTarget(rows, 6, 0), { sectionId: null, before: 'a' })
  // right above a header: the end of the section above
  assert.deepEqual(dropTarget(rows, 0, 2), { sectionId: null, before: null })
  assert.deepEqual(dropTarget(rows, 3, 7), { sectionId: 's2', before: null })
  // back next to itself, or not a row: nothing moves
  assert.equal(dropTarget(rows, 3, 3), null)
  assert.equal(dropTarget(rows, 3, 4), null)
  assert.equal(dropTarget(rows, -1, 2), null)
})

test('moveInSection moves among the repositories of the same section only', () => {
  const ws = sample()
  assert.equal(moveInSection(ws, 'd', -1), true)
  assert.deepEqual(reposIn(ws, 's1'), ['d', 'b'])
  assert.equal(moveInSection(ws, 'd', -1), false)
  assert.equal(moveInSection(ws, 'd', 99), true)
  assert.deepEqual(reposIn(ws, 's1'), ['b', 'd'])
  assert.equal(moveInSection(ws, 'a', 1), true)
  assert.deepEqual(reposIn(ws, null), ['c', 'a'])
  assert.equal(moveInSection(ws, 'e', 1), false)
})

test('deleteSection keeps its repositories, in no section; the last one removes the fields', () => {
  const ws = sample()
  deleteSection(ws, 's1')
  assert.deepEqual(shape(ws), ['-: a b c d', 'Two: e'])
  deleteSection(ws, 's2')
  assert.deepEqual(ws, { repos: ['a', 'b', 'c', 'd', 'e'] })
})

test('setSection leaves a repository already in that section where it is', () => {
  const ws = sample()
  assert.equal(setSection(ws, 'b', 's1'), false)
  assert.deepEqual(reposIn(ws, 's1'), ['b', 'd'])
  assert.equal(setSection(ws, 'b', 's2'), true)
  assert.deepEqual(shape(ws), ['-: a c', 'One: d', 'Two: e b'])
})

test('moveSection reorders the sections (clamped)', () => {
  const ws = sample()
  moveSection(ws, 's2', -5)
  assert.deepEqual(shape(ws), ['-: a c', 'Two: e', 'One: b d'])
  moveSection(ws, 's2', 0)
  assert.deepEqual(
    ws.sections!.map((s) => s.id),
    ['s2', 's1'],
  )
})

test('mapRepos renames, drops and merges paths; sections follow and stale entries go', () => {
  const ws = sample()
  ws.sectionOf!.gone = 's1'
  assert.equal(
    mapRepos(ws, (p) => (p === 'a' ? null : p === 'b' ? 'b2' : p === 'c' ? 'd' : p)),
    true,
  )
  // c became d: the first entry for a path wins with its section (c's: none), the later d is dropped
  assert.deepEqual(ws.repos, ['b2', 'd', 'e'])
  assert.deepEqual(ws.sectionOf, { b2: 's1', e: 's2' })
  assert.equal(
    mapRepos(ws, (p) => p),
    false,
  )
  // a workspace without sections gets no sectionOf
  const plain: SectionedWorkspace = { repos: ['x', 'y'] }
  mapRepos(plain, (p) => (p === 'x' ? null : p))
  assert.deepEqual(plain, { repos: ['y'] })
})

test('setAllFolded folds / unfolds every section and repository of the workspace only', () => {
  const ws = sample()
  // 'x' is another workspace's repository: left alone both ways
  let collapsed = setAllFolded(ws, ['x', 'b'], true)
  assert.deepEqual(collapsed, ['x', 'a', 'b', 'c', 'd', 'e'])
  assert.deepEqual(
    ws.sections!.map((s) => s.collapsed),
    [true, true],
  )
  assert.deepEqual(numberedRepos(ws), ['a', 'c'])
  collapsed = setAllFolded(ws, collapsed, false)
  assert.deepEqual(collapsed, ['x'])
  assert.deepEqual(
    ws.sections!.map((s) => s.collapsed),
    [false, false],
  )
})

test('foldState: what Collapse All / Expand All would change', () => {
  const ws = sample()
  const wt = (r: string) => r === 'a'
  assert.deepEqual(foldState(ws, [], wt), { canFold: true, canUnfold: false })
  setAllFolded(ws, [], true)
  assert.deepEqual(foldState(ws, ['a'], wt), { canFold: false, canUnfold: true })
  // a folded repository without worktrees has nothing to unfold
  ws.sections!.forEach((s) => (s.collapsed = false))
  assert.deepEqual(foldState(ws, ['c'], wt), { canFold: true, canUnfold: false })
  // no sections, no worktrees: nothing to do either way
  assert.deepEqual(foldState({ repos: ['c'] }, [], wt), { canFold: false, canUnfold: false })
})
