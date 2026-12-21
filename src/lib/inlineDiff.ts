/**
 * JetBrains-style change classification for a diff hunk. A run of deleted lines followed by added
 * lines is a change block: its old and new lines are paired by similarity, a pair is a *modified*
 * line, and the lines left unpaired are plain deletions/additions. The changed words of the
 * modified lines come from one word diff of the whole block, so text moved to the next line still
 * matches.
 */
import type { DiffLine } from './bindings/DiffLine'
import { diffChanges, type Change } from './diff3'

export type FragKind = 'mod' | 'add' | 'del'
/** A piece of a modified line; k is how its text changed (replaced, inserted, deleted: drawn blue,
 * green, gray as JetBrains does), null when it did not. */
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
/** The same for the modified lines of a block diffed together (a larger one is diffed pair by pair). */
const MAX_BLOCK_DIFF_TOKENS = 1500
/** Two changes on a line are folded into one across at most this many tokens… */
const MAX_FOLD_GAP_TOKENS = 3
/** …of which at most this many are words (see isFiller). */
const MAX_FOLD_GAP_WORDS = 1

// marks and joiners stay inside words so highlights never split a grapheme cluster
const W = '\\p{L}\\p{N}\\p{M}\\p{Extended_Pictographic}_\\u200D\\uFE0F'
const TOKEN = new RegExp(`[${W}]+|\\s+|[^\\s${W}]`, 'gu')
// scripts written without spaces between words are compared a character at a time (as JetBrains
// does): `改单` → `改商品` changes `单`, not the whole run of characters. Such words are split
// apart after TOKEN (Thai / Lao AM are letters that belong to the character before them).
const CONT = '\\p{Script=Han}\\p{Script=Hiragana}\\p{Script=Katakana}\\p{Script=Thai}\\p{Script=Lao}\\p{Script=Khmer}\\p{Script=Myanmar}'
const HAS_CONT = new RegExp(`[${CONT}]`, 'u')
const CONT_SPLIT = new RegExp(`[${CONT}][\\p{M}\\u0E33\\u0EB3\\u200D\\uFE0F]*|(?:(?![${CONT}])[${W}])+`, 'gu')
const CONT_CHAR = new RegExp(`^[${CONT}]`, 'u')
const WORD = new RegExp(`[${W}]`, 'u')
const isWord = (t: string) => WORD.test(t)
const isBlank = (t: string) => !/\S/.test(t)
/** The line breaks between the lines of a block (see blockTokens), one per side so that they never
 * match each other: a diff then always matches words rather than line breaks. Never drawn. */
const BREAK = ['\u0000old', '\u0000new'] as const
const isBreak = (t: string) => t === BREAK[0] || t === BREAK[1]
/** A token two changes on a line may be folded across: punctuation, spaces, or one character of a
 * continuous script (matching `的` between two rewritten phrases is chance, not a match). */
const isFiller = (t: string) => !isBreak(t) && (!isWord(t) || CONT_CHAR.test(t))

/** Similarity weight: punctuation counts for less than words, spaces not at all. */
const weight = (t: string) => (isBlank(t) ? 0 : isWord(t) ? 1 : 0.25)

/** A line's indentation and comment leader (` * `, `// `, `# `): compared with its paired line's,
 * not as words, so text moved between the lines of a comment still matches. */
const LEADER = /^[ \t]*(?:\*(?!\/)|\/\/+|#)?[ \t]*/

/** A line's leader and the tokens after it, with what similarity() needs; computed once per line. */
type Tokens = { lead: string; toks: string[]; counts: Map<string, number>; total: number }
function tokenize(s: string): Tokens {
  const lead = s.match(LEADER)?.[0] ?? ''
  const toks = (s.slice(lead.length).match(TOKEN) ?? []).flatMap((t) => (HAS_CONT.test(t) ? (t.match(CONT_SPLIT) ?? [t]) : [t]))
  const counts = new Map<string, number>()
  let total = 0
  for (const t of toks) {
    counts.set(t, (counts.get(t) ?? 0) + 1)
    total += weight(t)
  }
  return { lead, toks, counts, total }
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
    for (let i = n, j = m; i > 0 && j > 0;) {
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

/** How each token of `a` and of `b` changed. */
function tokenKinds(a: string[], b: string[]): [(FragKind | null)[], (FragKind | null)[]] {
  // Line breaks and spaces are not drawn: a side of a change with nothing else has no text, so the
  // other side's is inserted / deleted rather than replaced, and a change of line breaks and spaces
  // only (text moved to another line) is no change at all.
  const scan = (ts: string[], s: number, e: number) => {
    let text = false
    let brk = false
    for (let i = s; i < e; i++) {
      if (isBreak(ts[i])) brk = true
      else if (!isBlank(ts[i])) text = true
    }
    return { text, brk }
  }
  // a short run of punctuation and spaces between two changes is noise (`foo(a)` → `bar(b)`
  // matches only "("), so fold it into one replacement; two insertions (or deletions) stay apart,
  // the text between them being unchanged on the other side
  const gaps: (Change & { k: FragKind })[] = []
  for (const g of diffChanges(a, b)) {
    const sa = scan(a, g.aStart, g.aEnd)
    const sb = scan(b, g.bStart, g.bEnd)
    if (!sa.text && !sb.text && (sa.brk || sb.brk)) continue
    const k: FragKind = sa.text && sb.text ? 'mod' : sa.text ? 'del' : 'add'
    const prev = gaps.at(-1)
    const between = prev && g.aStart - prev.aEnd <= MAX_FOLD_GAP_TOKENS ? a.slice(prev.aEnd, g.aStart) : null
    const fold = prev && !(k === prev.k && k !== 'mod') && between?.every(isFiller) && between.filter(isWord).length <= MAX_FOLD_GAP_WORDS
    if (fold) {
      prev.aEnd = g.aEnd
      prev.bEnd = g.bEnd
      prev.k = 'mod'
    } else gaps.push({ ...g, k })
  }
  const ka = new Array<FragKind | null>(a.length).fill(null)
  const kb = new Array<FragKind | null>(b.length).fill(null)
  for (const g of gaps) {
    ka.fill(g.k, g.aStart, g.aEnd)
    kb.fill(g.k, g.bStart, g.bEnd)
  }
  return [ka, kb]
}

/** A block side's lines as one token list, joined by the side's break token; `start[i]` is where
 * line i's tokens begin. */
function blockTokens(lines: Tokens[], brk: string) {
  const toks: string[] = []
  const start = lines.map((l, i) => {
    if (i) toks.push(brk)
    toks.push(...l.toks)
    return toks.length - l.toks.length
  })
  return { toks, start }
}

/**
 * Changed-word segments of the modified lines of a change block (old side and new side, in pair
 * order), from one word diff of all of them; with the lines too long for that, each pair alone, and
 * a pair with a line too long for even that, none.
 */
function diffBlock(A: Tokens[], B: Tokens[]): [(Seg[] | null)[], (Seg[] | null)[]] {
  const size = (ls: Tokens[]) => ls.reduce((n, l) => n + l.toks.length + 1, 0)
  if (A.some((l) => l.toks.length > MAX_WORD_DIFF_TOKENS) || B.some((l) => l.toks.length > MAX_WORD_DIFF_TOKENS)) {
    if (A.length === 1) return [[null], [null]]
  } else if (A.length === 1 || size(A) + size(B) <= MAX_BLOCK_DIFF_TOKENS) {
    const sa = blockTokens(A, BREAK[0])
    const sb = blockTokens(B, BREAK[1])
    const [ka, kb] = tokenKinds(sa.toks, sb.toks)
    const leads = A.map((l, i) => leaderSegs(l.lead, B[i].lead))
    const perLine = (ls: Tokens[], side: typeof sa, kinds: (FragKind | null)[], s: 0 | 1) =>
      ls.map((l, i) => segments(leads[i][s], l.toks, kinds.slice(side.start[i], side.start[i] + l.toks.length)))
    return [perLine(A, sa, ka, 0), perLine(B, sb, kb, 1)]
  }
  const each = A.map((a, i) => diffBlock([a], [B[i]]))
  return [each.map(([[s]]) => s), each.map(([, [s]]) => s)]
}

/**
 * The leaders of a modified pair (old, new) as segments: the part both share is unchanged, the rest
 * replaced, or deleted / inserted when only one side has a rest; so `  foo()` → `  // foo()` marks
 * only the `// ` as inserted.
 */
function leaderSegs(old: string, neu: string): [Seg[], Seg[]] {
  let p = 0
  while (p < old.length && old[p] === neu[p]) p++
  const k: FragKind = p < old.length && p < neu.length ? 'mod' : p < old.length ? 'del' : 'add'
  const side = (lead: string) =>
    [
      { t: lead.slice(0, p), k: null },
      { t: lead.slice(p), k },
    ].filter((s) => s.t)
  return [side(old), side(neu)]
}

/**
 * A line as merged runs of changed and unchanged text after its leader's segments; null when
 * nothing visible after the leader is unchanged (highlights would be noise).
 */
function segments(lead: Seg[], toks: string[], kinds: (FragKind | null)[]): Seg[] | null {
  if (!toks.some((t, i) => kinds[i] === null && !isBlank(t))) return null
  // copies: the runs below grow by appending text to the last one
  const segs = lead.map((s) => ({ ...s }))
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
export function decorateHunk(lines: Pick<DiffLine, 'kind' | 'text'>[], limit = lines.length): { decos: LineDeco[]; rows: Row[] } {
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
    // the paired lines' words as one text: lines only added or deleted are drawn whole anyway
    const [segsA, segsB] = diffBlock(
      pairs.map(([p]) => A[p]),
      pairs.map(([, q]) => B[q]),
    )
    let x = 0
    let y = 0
    // a last pair past both ends (never drawn) also lays out the unpaired lines after the real last pair
    for (const [pi, [px, py]] of [...pairs, [dels.length, adds.length]].entries()) {
      for (let k = 0; k < Math.max(px - x, py - y); k++) rows.push([x + k < px ? dels[x + k] : null, y + k < py ? adds[y + k] : null])
      if (px < dels.length) {
        decos[dels[px]] = { kind: 'mod', segs: segsA[pi] }
        decos[adds[py]] = { kind: 'mod', segs: segsB[pi] }
        rows.push([dels[px], adds[py]])
      }
      x = px + 1
      y = py + 1
    }
  }
  return { decos, rows }
}
