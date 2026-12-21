import { test } from 'node:test'
import assert from 'node:assert/strict'
import { squashMessage } from '../src/lib/squashMessage.ts'

test('squashMessage: the only subject, the oldest as the title with all listed, or the branch', () => {
  assert.equal(squashMessage('feature/x', []), 'feature/x')
  assert.equal(squashMessage('feature/x', ['Add x']), 'Add x')
  assert.equal(squashMessage('feature/x', ['Add x', 'Fix x']), 'Add x\n\n* Add x\n* Fix x')
})
