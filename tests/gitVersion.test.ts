import { test } from 'node:test'
import assert from 'node:assert/strict'
import { gitTooOld, gitVersionNumber } from '../src/lib/gitVersion.ts'

test('the versions of Ubuntu 22.04, macOS, Windows and Linux builds against 2.36', () => {
  assert.equal(gitTooOld('git version 2.34.1'), true)
  assert.equal(gitTooOld('git version 2.35.9'), true)
  assert.equal(gitTooOld('git version 1.8.3.1'), true)
  assert.equal(gitTooOld('git version 2.36.0'), false)
  assert.equal(gitTooOld('git version 2.39.5 (Apple Git-154)'), false)
  assert.equal(gitTooOld('git version 2.45.1.windows.1'), false)
  assert.equal(gitTooOld('git version 3.0.0'), false)
  assert.equal(gitVersionNumber('git version 2.45.1.windows.1'), '2.45.1')
})

test('output that names no version is not reported as too old', () => {
  assert.equal(gitTooOld(''), false)
  assert.equal(gitTooOld('something else'), false)
})
