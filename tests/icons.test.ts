import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { parse } from 'svelte/compiler'

/** a node of Svelte's AST (its node types aren't exported) */
type Node = any

const dir = join(import.meta.dirname, '..', 'src')
const files = readdirSync(dir, { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('.svelte'))

/** Every node in the tree, depth first (any object with a `type`; covers elements, blocks and snippets alike). */
function* nodes(n: Node): Generator<Node> {
  if (!n || typeof n !== 'object') return
  if (Array.isArray(n)) {
    for (const c of n) yield* nodes(c)
    return
  }
  if (typeof n.type === 'string') yield n
  for (const [k, v] of Object.entries(n)) if (k !== 'parent' && k !== 'metadata') yield* nodes(v)
}

const attr = (el: Node, name: string) => el.attributes.find((a: Node) => a.type === 'Attribute' && a.name === name)
const isControl = (el: Node) =>
  el.name === 'button' || el.name === 'a' || !!attr(el, 'onclick') || attr(el, 'role')?.value?.[0]?.data === 'button'

/**
 * What a fragment shows: 'icon' when it is only <Icon>s (also inside {#if} branches), 'empty' when
 * nothing, 'other' when any text or other markup. Whitespace and comments don't count.
 */
function content(f: Node | null | undefined): 'icon' | 'empty' | 'other' {
  let icon = false
  for (const n of f?.nodes ?? []) {
    if (n.type === 'Comment' || (n.type === 'Text' && !n.data.trim())) continue
    if (n.type === 'Component' && n.name === 'Icon') icon = true
    else if (n.type === 'IfBlock') {
      const branches = [content(n.consequent), content(n.alternate)]
      if (branches.includes('other')) return 'other'
      icon ||= branches.includes('icon')
    } else return 'other'
  }
  return icon ? 'icon' : 'empty'
}

/** Icon-only controls without a tooltip: `file:line`. A `{...spread}` may carry one, so it counts as having it. */
function scan() {
  let controls = 0
  const missing: string[] = []
  for (const file of files) {
    const src = readFileSync(join(dir, file), 'utf8')
    for (const el of nodes(parse(src, { modern: true }).fragment)) {
      if (el.type !== 'RegularElement' || !isControl(el) || content(el.fragment) !== 'icon') continue
      controls++
      const named = attr(el, 'title') || attr(el, 'aria-label') || el.attributes.some((a: Node) => a.type === 'SpreadAttribute')
      if (!named) missing.push(`${file}:${src.slice(0, el.start).split('\n').length}`)
    }
  }
  return { controls, missing }
}

test('every icon-only button has a tooltip (title or aria-label)', () => {
  const { controls, missing } = scan()
  assert.ok(controls > 20, `expected the icon-only buttons to be found, got ${controls}`)
  assert.deepEqual(missing, [], 'icon-only controls without a title: it is their tooltip and their accessible name')
})
