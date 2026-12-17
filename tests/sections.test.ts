import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  groupRepos, numberedRepos, reposIn, sectionIdOf, placeRepo, moveInSection, addSection, deleteSection, renameInSections, type SectionedWorkspace,
} from '../src/lib/sections.ts'

/** a, b, c, d, e: b and d in section s1 ("One"), e in s2 ("Two") */
const sample = (): SectionedWorkspace => ({
  repos: ['a', 'b', 'c', 'd', 'e'],
  sections: [{ id: 's1', name: 'One' }, { id: 's2', name: 'Two' }],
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

test('renameInSections follows a repository that moved or left', () => {
  const ws = sample()
  renameInSections(ws, 'b', 'b2')
  assert.equal(ws.sectionOf!.b2, 's1')
  renameInSections(ws, 'd', null)
  assert.equal(ws.sectionOf!.d, undefined)
  renameInSections(ws, 'a', 'x')
  assert.equal(ws.sectionOf!.x, undefined)
})
