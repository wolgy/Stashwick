import { test } from 'node:test'
import assert from 'node:assert/strict'
import { linkify } from '../src/lib/links.ts'

const gh = { issue: 'https://github.com/acme/shop/issues/{n}', mergeRequest: null }
const linked = (text: string, ...args: Parameters<typeof linkify> extends [string, ...infer R] ? R : never) =>
  linkify(text, ...args)
    .filter((s) => s.url)
    .map((s) => [s.text, s.url])

test('web addresses, without the sentence punctuation after them', () => {
  assert.deepEqual(linked('See https://example.com/a?b=1#x. Also (http://x.org/p).', null, null), [
    ['https://example.com/a?b=1#x', 'https://example.com/a?b=1#x'],
    ['http://x.org/p', 'http://x.org/p'],
  ])
  // a bracket that belongs to the address stays
  assert.deepEqual(linked('https://en.wikipedia.org/wiki/Foo_(bar)', null, null)[0][0], 'https://en.wikipedia.org/wiki/Foo_(bar)')
  // also inside brackets of the sentence's own
  assert.deepEqual(linked('(see https://x.org/a_(b)). Done', null, null)[0][0], 'https://x.org/a_(b)')
  // and the text around is kept whole
  assert.equal(
    linkify('a https://x.org b', null, null)
      .map((s) => s.text)
      .join(''),
    'a https://x.org b',
  )
})

test('#123 on its own, not inside words, entities or addresses', () => {
  assert.deepEqual(linked('Fix (#12), closes #3; not abc#4, &#5; or https://x.org/#6', gh, null), [
    ['#12', 'https://github.com/acme/shop/issues/12'],
    ['#3', 'https://github.com/acme/shop/issues/3'],
    ['https://x.org/#6', 'https://x.org/#6'],
  ])
  assert.deepEqual(linked('step #1.5, a!=!2', { ...gh, mergeRequest: 'mr/{n}' }, null), [], 'not a decimal, not after a sign')
  assert.deepEqual(linked('#7 at the start', null, null), [], 'no hosting site known: no issue links')
})

test("GitLab's !123 and a repository's own tracker pattern", () => {
  const gl = { issue: 'https://gl/x/-/issues/{n}', mergeRequest: 'https://gl/x/-/merge_requests/{n}' }
  const jira = { pattern: '[A-Z]+-\\d+', url: 'https://acme.atlassian.net/browse/$0' }
  assert.deepEqual(linked('See !4 and SHOP-45 (#2)', gl, jira), [
    ['!4', 'https://gl/x/-/merge_requests/4'],
    ['SHOP-45', 'https://acme.atlassian.net/browse/SHOP-45'],
    ['#2', 'https://gl/x/-/issues/2'],
  ])
  // a broken pattern links nothing instead of failing; one that can match empty text links its other matches
  assert.deepEqual(linked('SHOP-1', null, { pattern: '[', url: 'u/$0' }), [])
  assert.deepEqual(linked('SHOP-1', null, { pattern: 'x*', url: 'u/$0' }), [])
  assert.deepEqual(linked('see SHOP-1', null, { pattern: '[A-Z]*-?\\d*', url: 'u/$0' }), [['SHOP-1', 'u/SHOP-1']])
})
