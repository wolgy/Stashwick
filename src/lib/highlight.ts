// Syntax colours for the diff viewer, by highlight.js. A language's grammar is loaded when a file of
// it is first shown; the text is coloured in the page (2 to 13 MB/s measured, so well under a frame
// for most files), each side as a whole where the diff has the whole file, so that a comment or a
// string that starts above a hunk is coloured in it too.
import type { HLJSApi, LanguageFn } from 'highlight.js'
import type { FileDiff } from './bindings/FileDiff'
import type { Seg } from './inlineDiff'
import { splitPath } from './paths'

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
/**
 * Long runs of letters and digits (a hex or base64 blob) that these grammars take a time to read that
 * grows with the square of the run's length: 150 lines of 2000 took C 12 s. C, C++ and Java are quick
 * inside a string, which is matched first here (with its escapes; and '"' starts none) and not counted.
 */
const OUTSIDE_STRINGS = /"(?:[^"\\]|\\.)*"|'"'|\\.|\w{50,}/g
const SLOW_RUNS: Record<string, RegExp> = { c: OUTSIDE_STRINGS, cpp: OUTSIDE_STRINGS, java: OUTSIDE_STRINGS, ini: /\w{50,}/g }
/** The most of them that is coloured, as the sum of the squares of their lengths: 0.2 s. */
const MAX_RUNS = 10_000_000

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

/** File extensions by grammar: its own name (`.css`) and these. */
const EXTENSIONS = new Map<string, string>([
  ...Object.keys(GRAMMARS).flatMap((g) => each(g, g)),
  ...each('bash', 'sh zsh ksh bats'),
  ...each('c', 'h'),
  ...each('clojure', 'clj cljs cljc edn'),
  ...each('cpp', 'cc cxx hpp hh hxx ino'),
  ...each('csharp', 'cs csx'),
  ...each('dos', 'bat cmd'),
  ...each('elixir', 'ex exs'),
  ...each('erlang', 'erl hrl'),
  ...each('fsharp', 'fs fsi fsx'),
  ...each('graphql', 'gql'),
  ...each('groovy', 'gradle'),
  ...each('haskell', 'hs'),
  ...each('ini', 'toml cfg conf editorconfig'),
  ...each('javascript', 'js jsx mjs cjs'),
  ...each('json', 'json5 jsonc webmanifest'),
  ...each('julia', 'jl'),
  ...each('kotlin', 'kt kts'),
  ...each('makefile', 'mk mak'),
  ...each('markdown', 'md mdx'),
  ...each('objectivec', 'm mm'),
  ...each('ocaml', 'ml mli'),
  ...each('perl', 'pl pm'),
  ...each('powershell', 'ps1 psm1 psd1'),
  ...each('protobuf', 'proto'),
  ...each('python', 'py pyi pyw'),
  ...each('ruby', 'rb rake gemspec'),
  ...each('rust', 'rs'),
  ...each('scala', 'sbt sc'),
  ...each('typescript', 'ts tsx mts cts'),
  ...each('xml', 'html htm xhtml svg vue svelte plist xsd xsl xslt csproj props targets jsp'),
  ...each('yaml', 'yml'),
])
/** Files known by their whole name. */
const NAMES = new Map<string, string>([
  ...each('bash', '.bashrc .bash_profile .zshrc .zprofile .profile .envrc'),
  ...each('cmake', 'cmakelists.txt'),
  ...each('dockerfile', 'containerfile'),
  ...each('ini', '.gitconfig .gitmodules .npmrc cargo.lock poetry.lock'),
  ...each('json', '.prettierrc .babelrc'),
  ...each('makefile', 'gnumakefile justfile'),
  ...each('ruby', 'gemfile rakefile podfile vagrantfile'),
  ...each('groovy', 'jenkinsfile'),
])
/** Map entries: each of `keys` (separated by spaces) with `value`. */
function each<T>(value: T, keys: string): [string, T][] {
  return keys.split(' ').map((k) => [k, value])
}

/** The grammar for a file, by its name; null: shown without colours. */
export function grammarOf(path: string): string | null {
  const name = splitPath(path).name.toLowerCase()
  const known = NAMES.get(name)
  if (known) return known
  // Dockerfile, Makefile and their variants (Dockerfile.dev)
  const stem = name.split('.')[0]
  if (stem === 'dockerfile' || stem === 'makefile') return stem
  return (name.includes('.') && EXTENSIONS.get(name.slice(name.lastIndexOf('.') + 1))) || null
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

/** highlight.js's scopes by colour group; null: back to the normal colour (code inside a string). */
const SCOPES = new Map<string, Group | null>([
  ...each<Group>('kw', 'keyword literal selector-tag name doctag section operator-keyword'),
  ...each<Group>('str', 'string regexp link code char'),
  ...each<Group>('num', 'number symbol bullet'),
  ...each<Group>('com', 'comment quote'),
  ...each<Group>('fn', 'title'),
  ...each<Group>('ty', 'type built_in'),
  ...each<Group>('at', 'attr attribute property variable template-variable selector-class selector-id selector-attr selector-pseudo'),
  ...each<Group>('me', 'meta'),
  ['subst', null],
])
/** The group of a span's classes (`hljs-title class_`); undefined: the one around it. */
function groupOf(cls: string): Group | null | undefined {
  const [scope, sub] = cls.split(' ')
  if (scope === 'hljs-title' && sub === 'class_') return 'ty'
  if (scope === 'hljs-variable' && sub === 'language_') return 'kw' // this, self
  return SCOPES.get(scope.replace('hljs-', ''))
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
  const slowRuns = SLOW_RUNS[g]
  // the text to colour in one go: the file, or a hunk when only the hunks are known
  type Text = { nos: number[]; lines: string[] }
  const colors: Colors = { old: [], new: [] }
  for (const side of ['old', 'new'] as const) {
    const texts: Text[] = []
    for (let k = 0; k <= d.hunks.length; k++) {
      if (!d.gaps || k === 0) texts.push({ nos: [], lines: [] })
      const text = texts[texts.length - 1]
      // a blank line after another is left out, as it has nothing to colour: several grammars take a time
      // that grows with the square of the blank lines in a row (100,000 took Scala 8 s)
      const add = (no: number, line: string) => {
        if (!line.trim() && text.lines.at(-1)?.trim() === '') return
        text.nos.push(no)
        text.lines.push(line)
      }
      const gap = d.gaps?.[k]
      gap?.lines.forEach((l, i) => add((side === 'old' ? gap.oldStart : gap.newStart) + i, l))
      for (const l of d.hunks[k]?.lines ?? []) {
        const no = side === 'old' ? l.oldNo : l.newNo
        if (no !== null && l.kind !== '\\') add(no, l.text)
      }
    }
    let chars = 0
    let slow = 0
    for (const l of texts.flatMap((x) => x.lines)) {
      if (l.length > MAX_LINE || (chars += l.length + 1) > MAX_CHARS) return null
      for (const r of (slowRuns && l.match(slowRuns)) || []) if (/^\w/.test(r)) slow += r.length ** 2
      if (slow > MAX_RUNS) return null
    }
    const color = (code: string) => linesOf(hljs!.highlight(code, { language: g, ignoreIllegals: true }).value)
    for (const { nos, lines } of texts) {
      const runs = BY_LINE.has(g) ? lines.map((l) => color(l)[0]) : color(lines.join('\n'))
      nos.forEach((no, i) => (colors[side][no] = runs[i]))
    }
  }
  return colors
}

/** A piece of a line as drawn, with its CSS class (DiffView): `s-kw` a syntax colour, `w-add` a changed word, '' neither. */
export type Piece = { t: string; cls: string }

/**
 * A line as drawn: its changed words (`segs`, see inlineDiff.ts) in the normal text colour, so that
 * they stand out and stay readable on their stronger background, and the rest in `runs`' colours.
 */
export function paint(text: string, segs: Seg[] | null | undefined, runs: Run[] | undefined): Piece[] {
  // the file's own text is drawn whatever a grammar made of it: runs that say otherwise are not used
  if (runs?.map((r) => r.t).join('') !== text) runs = [{ t: text, c: null }]
  const pieces: Piece[] = []
  let i = 0 // the run being taken from, and how much of it is used
  let used = 0
  for (const s of segs ?? [{ t: text, k: null }]) {
    if (s.k) pieces.push({ t: s.t, cls: `w-${s.k}` })
    for (let left = s.t.length; left > 0 && i < runs.length;) {
      const r = runs[i]
      const t = r.t.slice(used, used + left)
      left -= t.length
      used += t.length
      if (used === r.t.length) [i, used] = [i + 1, 0]
      if (!s.k) pieces.push({ t, cls: r.c ? `s-${r.c}` : '' })
    }
  }
  return pieces
}
