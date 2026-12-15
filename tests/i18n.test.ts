import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'
import en from '../src/lib/i18n/en/index.ts'
import { LOCALES, localize, setLocale, t, tRich, type Dict } from '../src/lib/i18n/index.ts'
import type { Msg } from '../src/lib/i18n/types.ts'

const root = join(import.meta.dirname, '..')
const forms = (m: Msg) => (typeof m === 'string' ? [m] : Object.values(m))
/** The `{name}` placeholders and markup tags of a message, all plural forms together. */
const shape = (m: Msg) => {
  const all = forms(m).join('\n')
  return {
    params: [...new Set([...all.matchAll(/\{(\w+)\}/g)].map((x) => x[1]))].sort(),
    // per form; a language with fewer plural forms has the same markup in each
    tags: [...new Set(forms(m).map((f) => [...f.matchAll(/<\/?(code|b|em|kbd)>/g)].map((x) => x[0]).join('')))].sort(),
  }
}

/** The rest of a `msg!(` call's arguments from `from` in `src`: up to the parenthesis that closes it. */
const args = (src: string, from: number) => {
  let i = from
  for (let depth = 1; depth; i++) depth += src[i] === '(' ? 1 : src[i] === ')' ? -1 : 0
  return src.slice(from, i - 1)
}

for (const { code } of LOCALES.filter((l) => l.code !== 'en')) {
  test(`${code}: same keys, placeholders and markup as English`, async () => {
    const d: Dict = (await import(`../src/lib/i18n/${code}/index.ts`)).default
    const problems: string[] = []
    for (const [area, msgs] of Object.entries(en)) {
      const tr = (d as Record<string, Record<string, Msg>>)[area] ?? {}
      for (const key of Object.keys(tr)) if (!(key in msgs)) problems.push(`${area}.${key}: not in English`)
      for (const [key, m] of Object.entries(msgs as Record<string, Msg>)) {
        const x = tr[key]
        if (x === undefined) {
          problems.push(`${area}.${key}: missing`)
          continue
        }
        if (typeof x !== 'string' && !x.other) problems.push(`${area}.${key}: plural without "other"`)
        // a plural form may leave out {count} (Japanese "1 件" is fine either way), but never add one English hasn't
        const want = shape(m)
        const got = shape(x)
        const extra = got.params.filter((p) => !want.params.includes(p))
        const lost = want.params.filter((p) => p !== 'count' && !got.params.includes(p))
        if (extra.length || lost.length) problems.push(`${area}.${key}: placeholders ${got.params} ≠ ${want.params}`)
        if (got.tags.join() !== want.tags.join()) problems.push(`${area}.${key}: markup ${got.tags} ≠ ${want.tags}`)
      }
    }
    assert.deepEqual(problems, [])
  })
}

test('every msg! key of the backend has an English text', () => {
  const files: string[] = []
  const walk = (dir: string) => {
    for (const f of readdirSync(dir)) {
      const p = join(dir, f)
      if (statSync(p).isDirectory()) walk(p)
      else if (p.endsWith('.rs')) files.push(p)
    }
  }
  walk(join(root, 'src-tauri/src'))
  const missing: string[] = []
  for (const f of files) {
    if (f.endsWith('i18n.rs')) continue // its tests use made-up keys
    const src = readFileSync(f, 'utf8')
    for (const m of src.matchAll(/msg!\(\s*"([^"]+)"/g)) {
      const key = m[1]
      const text = (en.be as Record<string, Msg>)[key]
      if (text === undefined) {
        missing.push(`${f.slice(root.length + 1)}: be.${key}`)
        continue
      }
      // the parameters passed (name = value) are the placeholders the text uses
      const passed = [...args(src, m.index + m[0].length).matchAll(/(?:^|,)\s*(\w+)\s*=(?!=)/g)].map((x) => x[1])
      const used = shape(text).params.filter((p) => !passed.includes(p))
      if (used.length) missing.push(`${f.slice(root.length + 1)}: be.${key} uses {${used}} but msg! does not pass it`)
    }
  }
  assert.deepEqual(missing, [])
})

test('t: parameters, plurals, fallback, markup', async () => {
  await setLocale('en')
  assert.equal(t('common.files', { count: 1 }), '1 file')
  assert.equal(t('common.files', { count: 3 }), '3 files')
  assert.equal(t('common.today', { time: '09:30' }), 'Today 09:30')
  assert.equal(t('common.today'), 'Today {time}')
  assert.equal(t('nope.nothing' as never), 'nope.nothing')
  assert.deepEqual(tRich('common.today', { time: '<code>x</code>' }), [{ tag: null, text: 'Today <code>x</code>' }])
})

test('localize: backend messages inside text, nested ones, bad ones', async () => {
  await setLocale('en')
  const m = (key: string, params: object) => `\x01${key}\x02${JSON.stringify(params)}\x03`
  assert.equal(localize(`before ${m('op.merge', {})} after`), 'before merge after')
  // what only looks like a message (in file content, a commit message) is left alone
  assert.equal(localize(`a ${m('nope', {})} b`), `a ${m('nope', {})} b`)
  assert.equal(localize('\x01op.merge\x02null\x03'), '\x01op.merge\x02null\x03')
  assert.equal(localize('plain text'), 'plain text')
  assert.equal(localize('\x01k\x02{bad json\x03'), '\x01k\x02{bad json\x03')
  // a message as another's parameter (Rust: msg!("workspace.inProgress", op = msg!("op.merge")))
  assert.equal(localize(m('workspace.inProgress', { op: m('op.merge', {}) })), 'merge in progress')
  await setLocale('de')
  assert.notEqual(localize(m('op.merge', {})), 'be.op.merge')
  await setLocale('en')
})
