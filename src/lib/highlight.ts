// Syntax colours for the diff viewer, by highlight.js. A language's grammar is loaded when a file of
// it is first shown; the text is coloured in the page (2 to 13 MB/s measured, so well under a frame
// for most files), each side as a whole where the diff has the whole file, so that a comment or a
// string that starts above a hunk is coloured in it too.
import type { HLJSApi, LanguageFn } from 'highlight.js'
import type { FileDiff } from './bindings/FileDiff'
import type { Seg } from './inlineDiff'

/** A colour group: the `--s-…` variables in app.css. */
export type Group = 'kw' | 'str' | 'num' | 'com' | 'fn' | 'ty' | 'at' | 'me'
/** A piece of a line in one colour; null: the normal text colour. */
export type Run = { t: string; c: Group | null }
/** The coloured lines of a diff's two sides, by line number. */
export type Colors = Record<'old' | 'new', (Run[] | undefined)[]>

/** More text than this on a side isn't coloured: it would hold up the page for over 0.1 s. */
const MAX_CHARS = 300_000
/** Nor is a file with a longer line (minified code): thousands of pieces to draw in one line. */
const MAX_LINE = 2000

type Loader = () => Promise<{ default: LanguageFn }>
const GRAMMARS: Record<string, Loader> = {
  bash: () => import('highlight.js/lib/languages/bash'),
  c: () => import('highlight.js/lib/languages/c'),
  clojure: () => import('highlight.js/lib/languages/clojure'),
  cmake: () => import('highlight.js/lib/languages/cmake'),
  cpp: () => import('highlight.js/lib/languages/cpp'),
  csharp: () => import('highlight.js/lib/languages/csharp'),
  css: () => import('highlight.js/lib/languages/css'),
  dart: () => import('highlight.js/lib/languages/dart'),
  dockerfile: () => import('highlight.js/lib/languages/dockerfile'),
  dos: () => import('highlight.js/lib/languages/dos'),
  elixir: () => import('highlight.js/lib/languages/elixir'),
  erlang: () => import('highlight.js/lib/languages/erlang'),
  fsharp: () => import('highlight.js/lib/languages/fsharp'),
  go: () => import('highlight.js/lib/languages/go'),
  graphql: () => import('highlight.js/lib/languages/graphql'),
  groovy: () => import('highlight.js/lib/languages/groovy'),
  haskell: () => import('highlight.js/lib/languages/haskell'),
  ini: () => import('highlight.js/lib/languages/ini'),
  java: () => import('highlight.js/lib/languages/java'),
  javascript: () => import('highlight.js/lib/languages/javascript'),
  json: () => import('highlight.js/lib/languages/json'),
  julia: () => import('highlight.js/lib/languages/julia'),
  kotlin: () => import('highlight.js/lib/languages/kotlin'),
  less: () => import('highlight.js/lib/languages/less'),
  lua: () => import('highlight.js/lib/languages/lua'),
  makefile: () => import('highlight.js/lib/languages/makefile'),
  markdown: () => import('highlight.js/lib/languages/markdown'),
  nginx: () => import('highlight.js/lib/languages/nginx'),
  nix: () => import('highlight.js/lib/languages/nix'),
  objectivec: () => import('highlight.js/lib/languages/objectivec'),
  ocaml: () => import('highlight.js/lib/languages/ocaml'),
  perl: () => import('highlight.js/lib/languages/perl'),
  php: () => import('highlight.js/lib/languages/php'),
  powershell: () => import('highlight.js/lib/languages/powershell'),
  properties: () => import('highlight.js/lib/languages/properties'),
  protobuf: () => import('highlight.js/lib/languages/protobuf'),
  python: () => import('highlight.js/lib/languages/python'),
  r: () => import('highlight.js/lib/languages/r'),
  ruby: () => import('highlight.js/lib/languages/ruby'),
  rust: () => import('highlight.js/lib/languages/rust'),
  scala: () => import('highlight.js/lib/languages/scala'),
  scss: () => import('highlight.js/lib/languages/scss'),
  sql: () => import('highlight.js/lib/languages/sql'),
  swift: () => import('highlight.js/lib/languages/swift'),
  typescript: () => import('highlight.js/lib/languages/typescript'),
  xml: () => import('highlight.js/lib/languages/xml'),
  yaml: () => import('highlight.js/lib/languages/yaml'),
}
/** The grammars a grammar hands parts of a file to (a page's scripts and styles, JSX's tags). */
const EMBEDS: Record<string, string[]> = {
  xml: ['javascript', 'css'],
  // JSX, html`` and css``
  javascript: ['xml', 'css'],
  typescript: ['xml', 'css'],
  markdown: ['xml'],
  php: ['xml'],
  dockerfile: ['bash'],
}

/** Coloured a line at a time: a pattern of this grammar runs across lines, and took 5 s for 2000 lines
 * of `.example.com`. A TOML string over several lines is then coloured by each line. */
const BY_LINE = new Set(['ini'])

/** Extensions other than the grammar's own name. */
const EXTENSIONS: Record<string, string> = {
  ...Object.fromEntries(Object.keys(GRAMMARS).map((g) => [g, g])),
  ...spread('bash', 'sh zsh ksh bats'),
  ...spread('c', 'h'),
  ...spread('clojure', 'clj cljs cljc edn'),
  ...spread('cpp', 'cc cxx hpp hh hxx ino'),
  ...spread('csharp', 'cs csx'),
  ...spread('dos', 'bat cmd'),
  ...spread('elixir', 'ex exs'),
  ...spread('erlang', 'erl hrl'),
  ...spread('fsharp', 'fs fsi fsx'),
  ...spread('graphql', 'gql'),
  ...spread('groovy', 'gradle'),
  ...spread('haskell', 'hs'),
  ...spread('ini', 'toml cfg conf editorconfig'),
  ...spread('javascript', 'js jsx mjs cjs'),
  ...spread('json', 'json5 jsonc webmanifest'),
  ...spread('julia', 'jl'),
  ...spread('kotlin', 'kt kts'),
  ...spread('makefile', 'mk mak'),
  ...spread('markdown', 'md mdx'),
  ...spread('objectivec', 'm mm'),
  ...spread('ocaml', 'ml mli'),
  ...spread('perl', 'pl pm'),
  ...spread('powershell', 'ps1 psm1 psd1'),
  ...spread('protobuf', 'proto'),
  ...spread('python', 'py pyi pyw'),
  ...spread('ruby', 'rb rake gemspec'),
  ...spread('rust', 'rs'),
  ...spread('scala', 'sbt sc'),
  ...spread('typescript', 'ts tsx mts cts'),
  ...spread('xml', 'html htm xhtml svg vue svelte plist xsd xsl xslt csproj props targets jsp'),
  ...spread('yaml', 'yml'),
}
/** Files known by their whole name. */
const NAMES: Record<string, string> = {
  ...spread('bash', '.bashrc .bash_profile .zshrc .zprofile .profile .envrc'),
  ...spread('cmake', 'cmakelists.txt'),
  ...spread('dockerfile', 'containerfile'),
  ...spread('ini', '.gitconfig .gitmodules .npmrc cargo.lock poetry.lock'),
  ...spread('json', '.prettierrc .babelrc'),
  ...spread('makefile', 'gnumakefile justfile'),
  ...spread('ruby', 'gemfile rakefile podfile vagrantfile'),
  ...spread('groovy', 'jenkinsfile'),
}
function spread(grammar: string, keys: string) {
  return Object.fromEntries(keys.split(' ').map((k) => [k, grammar]))
}

/** The grammar for a file, by its name; null: shown without colours. */
export function grammarOf(path: string): string | null {
  const name = (path.split('/').pop() ?? '').toLowerCase()
  // own: a file may be called `constructor`
  const own = (o: Record<string, string>, k: string) => (Object.hasOwn(o, k) ? o[k] : null)
  if (own(NAMES, name)) return NAMES[name]
  // Dockerfile, Makefile and their variants (Dockerfile.dev)
  const stem = name.split('.')[0]
  if (stem === 'dockerfile' || stem === 'makefile') return stem
  return name.includes('.') ? own(EXTENSIONS, name.slice(name.lastIndexOf('.') + 1)) : null
}

let hljs: HLJSApi | null = null
const withEmbeds = (g: string) => [g, ...(EMBEDS[g] ?? [])]
/** Whether `g` is loaded with the ones it hands parts to (another grammar may have loaded only `g`). */
export const grammarReady = (g: string) => withEmbeds(g).every((n) => !!hljs?.getLanguage(n))
/** Load grammar `g` and the ones it hands parts to. */
export async function loadGrammar(g: string): Promise<void> {
  const names = withEmbeds(g)
  const [core, ...langs] = await Promise.all([import('highlight.js/lib/core'), ...names.map((n) => GRAMMARS[n]())])
  hljs = core.default
  names.forEach((n, i) => hljs!.getLanguage(n) || hljs!.registerLanguage(n, langs[i].default))
}

/** highlight.js's scopes by colour group; `''`: back to the normal colour (code inside a string). */
const SCOPES: Record<string, Group | ''> = {
  ...groups('kw', 'keyword literal selector-tag name doctag section operator-keyword'),
  ...groups('str', 'string regexp link code char'),
  ...groups('num', 'number symbol bullet'),
  ...groups('com', 'comment quote'),
  ...groups('fn', 'title'),
  ...groups('ty', 'type built_in'),
  ...groups('at', 'attr attribute property variable template-variable selector-class selector-id selector-attr selector-pseudo'),
  ...groups('me', 'meta'),
  subst: '',
}
function groups(c: Group, scopes: string) {
  return Object.fromEntries(scopes.split(' ').map((s) => [s, c]))
}
/** The group of a span's classes (`hljs-title class_`); undefined: the one around it. */
function groupOf(cls: string): Group | null | undefined {
  const [scope, sub] = cls.split(' ')
  if (scope === 'hljs-title' && sub === 'class_') return 'ty'
  if (scope === 'hljs-variable' && sub === 'language_') return 'kw' // this, self
  const g = SCOPES[scope.replace('hljs-', '')]
  return g === '' ? null : g
}

const ENTITIES: Record<string, string> = { '&amp;': '&', '&lt;': '<', '&gt;': '>', '&quot;': '"', '&#x27;': "'" }
/** The lines of highlight.js's HTML: nested spans around escaped text, nothing else. */
function linesOf(html: string): Run[][] {
  const lines: Run[][] = [[]]
  const open: (Group | null)[] = [null]
  for (const [part, cls] of html.matchAll(/<span class="([^"]*)">|<\/span>|[^<]+/g)) {
    const c = open[open.length - 1]
    if (cls !== undefined) {
      const g = groupOf(cls)
      open.push(g === undefined ? c : g)
    } else if (part === '</span>') open.pop()
    else {
      part
        .replace(/&(?:amp|lt|gt|quot|#x27);/g, (e) => ENTITIES[e])
        .split('\n')
        .forEach((t, i) => {
          if (i) lines.push([])
          const line = lines[lines.length - 1]
          const last = line[line.length - 1]
          // a grammar without the `u` flag can end a span inside an emoji
          if (last && /[\uD800-\uDBFF]$/.test(last.t) && /^[\uDC00-\uDFFF]/.test(t)) {
            last.t += t[0]
            t = t.slice(1)
          }
          if (last?.c === c) last.t += t
          else if (t) line.push({ t, c })
        })
    }
  }
  return lines
}

/** Colour the sides of `d` with grammar `g` (loaded); null when it is too long, or not a text diff. */
export function colorDiff(d: FileDiff, g: string): Colors | null {
  if (!hljs || !d.hunks.length) return null
  // the text to colour in one go: the file, or a hunk when only the hunks are known
  type Text = { nos: number[]; lines: string[] }
  const colors: Colors = { old: [], new: [] }
  for (const side of ['old', 'new'] as const) {
    const texts: Text[] = []
    let text: Text = { nos: [], lines: [] }
    const add = (no: number, line: string) => (text.nos.push(no), text.lines.push(line))
    for (let k = 0; k <= d.hunks.length; k++) {
      if (!d.gaps || k === 0) texts.push((text = { nos: [], lines: [] }))
      const gap = d.gaps?.[k]
      gap?.lines.forEach((l, i) => add((side === 'old' ? gap.oldStart : gap.newStart) + i, l))
      for (const l of d.hunks[k]?.lines ?? []) {
        const no = side === 'old' ? l.oldNo : l.newNo
        if (no !== null && l.kind !== '\\') add(no, l.text)
      }
    }
    let chars = 0
    for (const x of texts) for (const l of x.lines) if (l.length > MAX_LINE || (chars += l.length + 1) > MAX_CHARS) return null
    for (const x of texts) {
      // a CRLF file's \r is left out meanwhile: the css grammars turn some into another line break
      const lines = x.lines.map((l) => (l.endsWith('\r') ? l.slice(0, -1) : l))
      const color = (code: string) => linesOf(hljs!.highlight(code, { language: g, ignoreIllegals: true }).value)
      const runs = BY_LINE.has(g) ? lines.map((l) => color(l)[0]) : color(lines.join('\n'))
      x.nos.forEach((no, i) => (colors[side][no] = lines[i] === x.lines[i] ? runs[i] : [...(runs[i] ?? []), { t: '\r', c: null }]))
    }
  }
  return colors
}

/**
 * A line as drawn: its changed words (`segs`, see inlineDiff.ts) in the normal text colour, so that
 * they stand out and stay readable on their stronger background, and the rest in `runs`' colours.
 */
export function paint(text: string, segs: Seg[] | null | undefined, runs: Run[] | undefined): { k: Seg['k']; runs: Run[] }[] {
  // the file's own text is drawn whatever a grammar made of it: runs that say otherwise are not used
  if (runs?.map((r) => r.t).join('') !== text) runs = [{ t: text, c: null }]
  if (!segs) return [{ k: null, runs }]
  let i = 0 // the run being taken from, and how much of it is used
  let used = 0
  return segs.map((s) => {
    const out: Run[] = []
    for (let left = s.t.length; left > 0 && i < runs!.length;) {
      const r = runs![i]
      const t = r.t.slice(used, used + left)
      left -= t.length
      used += t.length
      if (used === r.t.length) [i, used] = [i + 1, 0]
      out.push({ t, c: r.c })
    }
    return { k: s.k, runs: s.k ? [{ t: s.t, c: null }] : out }
  })
}
