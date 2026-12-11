/**
 * JetBrains-style change classification for a diff hunk. A run of deleted lines followed by added
 * lines is a change block: its old and new lines are paired by similarity, a pair is a *modified*
 * line with its changed words marked, and the lines left unpaired are plain deletions/additions.
 */
import type { DiffLine } from './bindings/DiffLine'
import { diffChanges } from './diff3'

export type FragKind = 'mod' | 'add' | 'del'
/** A piece of a line; k is null for text that did not change. */
export type Seg = { t: string; k: FragKind | null }
/** How to draw a line: its background kind and the changed fragments (null = no word highlights). */
export type LineDeco = { kind: FragKind | null; segs: Seg[] | null }
/** A side-by-side row: hunk line indices of the old and new side (null = empty cell). */
export type Row = [number | null, number | null]

/** Pairing compares every old line with every new one; beyond this, only line k with line k. */
const MAX_PAIRINGS = 10000
/** Lines less similar than this are an unrelated deletion + addition, not one modified line. */
const MIN_SIMILARITY = 0.4
/** A word diff of longer lines (minified code) costs more than its highlights are worth. */
const MAX_WORD_DIFF_TOKENS = 500

// marks and joiners stay inside words so highlights never split a grapheme cluster
const W = '\\p{L}\\p{N}\\p{M}\\p{Extended_Pictographic}_\\u200D\\uFE0F'
const TOKEN = new RegExp(`[${W}]+|\\s+|[^\\s${W}]`, 'gu')
const WORD = new RegExp(`[${W}]`, 'u')
const isWord = (t: string) => WORD.test(t)
const isBlank = (t: string) => !/\S/.test(t)

/** Similarity weight: punctuation counts for less than words, spaces not at all. */
const weight = (t: string) => (isBlank(t) ? 0 : isWord(t) ? 1 : 0.25)

/** A line's tokens with what similarity() needs, computed once per line. */
type Tokens = { toks: string[]; counts: Map<string, number>; total: number }
function tokenize(s: string): Tokens {
  const toks = s.match(TOKEN) ?? []
  const counts = new Map<string, number>()
  let total = 0
  for (const t of toks) {
    counts.set(t, (counts.get(t) ?? 0) + 1)
    total += weight(t)
  }
  return { toks, counts, total }
}

/** Dice similarity of two lines' weighted token multisets. */
function similarity(a: Tokens, b: Tokens): number {
  if (!a.total && !b.total) return 1 // two blank lines are the same
  const [small, big] = a.counts.size < b.counts.size ? [a, b] : [b, a]
  let common = 0
  for (const [t, n] of small.counts) common += Math.min(n, big.counts.get(t) ?? 0) * weight(t)
  return (2 * common) / (a.total + b.total)
}

/** Monotone pairing of old to new lines with the largest total similarity: [oldIdx, newIdx][]. */
function pairLines(a: Tokens[], b: Tokens[]): [number, number][] {
  const n = a.length
  const m = b.length
  const out: [number, number][] = []
  if (n * m > MAX_PAIRINGS) {
    for (let k = 0; k < Math.min(n, m); k++) if (similarity(a[k], b[k]) >= MIN_SIMILARITY) out.push([k, k])
  } else {
    const best = Array.from({ length: n + 1 }, () => new Float64Array(m + 1))
    for (let i = 1; i <= n; i++)
      for (let j = 1; j <= m; j++) {
        const s = similarity(a[i - 1], b[j - 1])
        best[i][j] = Math.max(best[i - 1][j], best[i][j - 1], s >= MIN_SIMILARITY ? best[i - 1][j - 1] + s : 0)
      }
    for (let i = n, j = m; i > 0 && j > 0; ) {
      if (best[i][j] === best[i - 1][j]) i--
      else if (best[i][j] === best[i][j - 1]) j--
      else out.push([--i, --j])
    }
    out.reverse()
  }
  // nothing alike, as many old as new lines: a rewrite of each line in place
  if (!out.length && n === m) for (let k = 0; k < n; k++) out.push([k, k])
  return out
}

/** Changed-word segments of both lines of a modified pair. */
function diffWords(a: string[], b: string[]): [Seg[] | null, Seg[] | null] {
  if (a.length > MAX_WORD_DIFF_TOKENS || b.length > MAX_WORD_DIFF_TOKENS) return [null, null]
  // a short run of punctuation and spaces between two changes is noise (`foo(a)` → `bar(b)`
  // matches only "("), so fold it into one change
  const gaps = diffChanges(a, b).reduce<ReturnType<typeof diffChanges>>((acc, g) => {
    const prev = acc[acc.length - 1]
    const between = prev ? a.slice(prev.aEnd, g.aStart) : []
    if (prev && between.length <= 3 && !between.some(isWord)) Object.assign(prev, { aEnd: g.aEnd, bEnd: g.bEnd })
    else acc.push({ ...g })
    return acc
  }, [])

  const ka: (FragKind | null)[] = new Array(a.length).fill(null)
  const kb: (FragKind | null)[] = new Array(b.length).fill(null)
  for (const g of gaps) {
    const k: FragKind = g.aEnd > g.aStart && g.bEnd > g.bStart ? 'mod' : g.aEnd > g.aStart ? 'del' : 'add'
    ka.fill(k, g.aStart, g.aEnd)
    kb.fill(k, g.bStart, g.bEnd)
  }
  return [segments(a, ka), segments(b, kb)]
}

/** Merged runs of equal kind; null when nothing visible is unchanged (highlights would be noise). */
function segments(toks: string[], kinds: (FragKind | null)[]): Seg[] | null {
  if (!toks.some((t, i) => kinds[i] === null && !isBlank(t))) return null
  const segs: Seg[] = []
  toks.forEach((t, i) => {
    const last = segs[segs.length - 1]
    if (last && last.k === kinds[i]) last.t += t
    else segs.push({ t, k: kinds[i] })
  })
  return segs
}

/**
 * Decorations for the first `limit` lines of a hunk (one per line) and their side-by-side rows:
 * a modified line sits beside its pair, and the unpaired runs between pairs share rows.
 */
export function decorateHunk(
  lines: Pick<DiffLine, 'kind' | 'text'>[],
  limit = lines.length,
): { decos: LineDeco[]; rows: Row[] } {
  const n = Math.min(limit, lines.length)
  const decos: LineDeco[] = lines.slice(0, n).map((l) => ({
    kind: l.kind === '+' ? 'add' : l.kind === '-' ? 'del' : null,
    segs: null,
  }))
  const rows: Row[] = []
  let i = 0
  while (i < n) {
    if (lines[i].kind === ' ' || lines[i].kind === '\\') {
      rows.push([i, i])
      i++
      continue
    }
    const dels: number[] = []
    const adds: number[] = []
    while (i < n && lines[i].kind === '-') dels.push(i++)
    while (i < n && lines[i].kind === '\\') i++
    while (i < n && lines[i].kind === '+') adds.push(i++)
    while (i < n && lines[i].kind === '\\') i++

    const A = dels.map((k) => tokenize(lines[k].text))
    const B = adds.map((k) => tokenize(lines[k].text))
    const pairs = dels.length && adds.length ? pairLines(A, B) : []
    let x = 0
    let y = 0
    for (const [px, py] of [...pairs, [dels.length, adds.length]]) {
      for (let k = 0; k < Math.max(px - x, py - y); k++)
        rows.push([x + k < px ? dels[x + k] : null, y + k < py ? adds[y + k] : null])
      if (px < dels.length) {
        const [sa, sb] = diffWords(A[px].toks, B[py].toks)
        decos[dels[px]] = { kind: 'mod', segs: sa }
        decos[adds[py]] = { kind: 'mod', segs: sb }
        rows.push([dels[px], adds[py]])
      }
      x = px + 1
      y = py + 1
    }
  }
  return { decos, rows }
}
