/**
 * Translations. `t('area.key', { name })` gives the text of a message in the current language,
 * falling back to English for a key the language doesn't have. English lives in `./en/<area>.ts`
 * (the source of the keys and of their types), every other language in `./<locale>/<area>.ts`
 * with the same keys (see types.ts). Only the language in use is loaded.
 *
 * `t` is reactive: a template or `$derived` that calls it updates when the language changes.
 * Code that runs once (a module-level constant) would keep the old language, so call `t` where
 * the text is used.
 *
 * The Rust backend sends its messages as keys too, not as English (see `localize`).
 */
import { invoke } from '@tauri-apps/api/core'
import { createSubscriber } from 'svelte/reactivity'
import { newest } from '../newest'
import en from './en'
import type { Msg, Params, Translation } from './types'

export type { Params } from './types'

type Messages = typeof en
/** Every message key, `area.key`. */
export type Key = { [A in keyof Messages]: `${A & string}.${keyof Messages[A] & string}` }[keyof Messages]
/** A language's messages: every area of the English ones, translated. */
export type Dict = { [A in keyof Messages]: Translation<Messages[A]> }

/** The languages, each named in itself (for the Settings menu). */
export const LOCALES = [
  { code: 'en', name: 'English' },
  { code: 'zh-CN', name: '简体中文' },
  { code: 'ja', name: '日本語' },
  { code: 'ko', name: '한국어' },
  { code: 'es', name: 'Español' },
  { code: 'fr', name: 'Français' },
  { code: 'de', name: 'Deutsch' },
] as const
export type Locale = (typeof LOCALES)[number]['code']
/** The Language setting: a language, or 'auto' for the system's. */
export type LocaleSetting = Locale | 'auto'

const loaders: Record<Exclude<Locale, 'en'>, () => Promise<{ default: Dict }>> = {
  'zh-CN': () => import('./zh-CN'),
  ja: () => import('./ja'),
  ko: () => import('./ko'),
  es: () => import('./es'),
  fr: () => import('./fr'),
  de: () => import('./de'),
}

let current: Locale = 'en'
let dict: Dict = en
let plurals = new Intl.PluralRules('en')
let changed = () => {}
const subscribe = createSubscriber((update) => {
  changed = update
  return () => (changed = () => {})
})

/**
 * The system's preferred languages, most preferred first. The OS's, from the backend: a WebView may
 * report only the app's own language (WKWebView: "en-US" for an app without localizations). Until
 * then, or outside the app (tests), the WebView's.
 */
let systemPrefs: readonly string[] = globalThis.navigator?.languages?.length
  ? navigator.languages
  : [globalThis.navigator?.language ?? 'en']
let prefsLoaded: Promise<void> | undefined
const loadSystemPrefs = () =>
  (prefsLoaded ??= invoke<string[]>('system_locales').then(
    (l) => void (l.length && (systemPrefs = l)),
    () => {},
  ))

/**
 * The locale for formatting dates and numbers: the system's own tag when it has the language in use
 * (en-GB, de-CH, es-MX keep their formats), the system's first when the UI fell back to English
 * because Stashwick doesn't have the system's language (ru-RU keeps Russian dates), else the language
 * in use.
 */
export function formatLocale(): string {
  subscribe()
  const base = current.split('-')[0]
  return (
    systemPrefs.find((p) => p.toLowerCase().split('-')[0] === base) ??
    (current === 'en' && systemLocale() === 'en' ? systemPrefs[0] : current)
  )
}

/** The system's language among the ones Stashwick has, else English. Any Chinese gets Simplified Chinese. */
export function systemLocale(): Locale {
  for (const p of systemPrefs) {
    const tag = p.toLowerCase()
    if (tag.startsWith('zh')) return 'zh-CN'
    const found = LOCALES.find((l) => l.code === tag.split('-')[0])
    if (found) return found.code
  }
  return 'en'
}

const localeLoad = newest()
/** Switch to the language of a Language setting, loading it first. English stays when loading fails. */
export async function setLocale(setting: LocaleSetting) {
  await loadSystemPrefs()
  const next = setting === 'auto' ? systemLocale() : setting
  const isNewest = localeLoad.begin()
  let d: Dict = en
  if (next !== 'en') {
    try {
      d = (await loaders[next]()).default
    } catch (e) {
      console.error(`language ${next}:`, e)
      return
    }
  }
  if (!isNewest()) return // a later call won
  current = next
  dict = d
  plurals = new Intl.PluralRules(next)
  if (globalThis.document) document.documentElement.lang = next
  changed()
}

function lookup(d: Dict, key: string): Msg | undefined {
  const dot = key.indexOf('.')
  return (d as Record<string, Record<string, Msg> | undefined>)[key.slice(0, dot)]?.[key.slice(dot + 1)]
}

/** The text of a message, plural form picked by `params.count`, without filling in the parameters. */
function template(key: string, params?: Params): string {
  const m = lookup(dict, key) ?? lookup(en, key)
  if (m === undefined) return key
  if (typeof m === 'string') return m
  return m[plurals.select(Number(params?.count ?? 0))] ?? m.other
}

const fill = (text: string, params?: Params) =>
  params ? text.replace(/\{(\w+)\}/g, (all, name: string) => (name in params ? String(params[name]) : all)) : text

/** The text of message `key` in the current language, with `{name}` replaced by `params.name`. */
export function t(key: Key, params?: Params): string {
  subscribe()
  return fill(template(key, params), params)
}

/** The parameters of a message about a large number: `count` picks the plural form, `{n}` shows it grouped the language's way (1,234). */
export const counted = (count: number): Params => ({ count, n: count.toLocaleString(formatLocale()) })

/** A piece of a rich message: plain text, or text in a `<code>`, `<b>`, `<em>` or `<kbd>` element. */
export interface Segment {
  tag: 'code' | 'b' | 'em' | 'kbd' | null
  text: string
}
/**
 * A message with markup as pieces, for `<Rich>`. The markup comes from the message only, never
 * from the parameters: a parameter is always plain text.
 */
export function tRich(key: Key, params?: Params): Segment[] {
  subscribe()
  const out: Segment[] = []
  const text = template(key, params)
  const re = /<(code|b|em|kbd)>(.*?)<\/\1>/gs
  let at = 0
  for (const m of text.matchAll(re)) {
    if (m.index > at) out.push({ tag: null, text: fill(text.slice(at, m.index), params) })
    out.push({ tag: m[1] as Segment['tag'], text: fill(m[2], params) })
    at = m.index + m[0].length
  }
  if (at < text.length) out.push({ tag: null, text: fill(text.slice(at), params) })
  return out
}

// ───────── messages from the backend ─────────

/**
 * A backend message is `\x01key\x02params\x03`, with the key without `be.` and the parameters as a
 * JSON object (src-tauri/src/i18n.rs). JSON escapes control characters, so the parameters never
 * contain \x03. A message can sit inside other text (git's output) and a parameter can hold another
 * message.
 */
const MARKER = /\x01([\w.-]+)\x02([^\x03]*)\x03/g

/**
 * `text` with every backend message in it replaced by its text in the current language. Only known
 * keys with an object of parameters count: anything else that looks like one (file content, a
 * commit message) stays as it is.
 */
export function localize(text: string): string {
  if (!text.includes('\x01')) return text
  return text.replace(MARKER, (all, key: string, json: string) => {
    if (lookup(en, `be.${key}`) === undefined) return all
    let params: Params
    try {
      params = JSON.parse(json)
    } catch {
      return all
    }
    if (!params || typeof params !== 'object' || Array.isArray(params)) return all
    for (const [k, v] of Object.entries(params)) if (typeof v === 'string') params[k] = localize(v)
    return t(`be.${key}` as Key, params)
  })
}

/** `localize` on every string in a value from the backend (objects and arrays are changed in place). */
export function localizeDeep<T>(v: T): T {
  if (typeof v === 'string') return localize(v) as T
  if (Array.isArray(v)) {
    for (let i = 0; i < v.length; i++) v[i] = localizeDeep(v[i])
  } else if (v && typeof v === 'object') {
    const o = v as Record<string, unknown>
    for (const k in o) o[k] = localizeDeep(o[k])
  }
  return v
}
