/** Line diff (Myers) and 3-way merge used by the conflict resolver. */

function splitLines(s: string): string[] {
  if (!s) return []
  return s.match(/[^\n]*\n|[^\n]+$/g) ?? []
}

export interface Change {
  aStart: number
  aEnd: number
  bStart: number
  bEnd: number
}

/** Matched index pairs (i in a, j in b), ascending. Lines are compared as numbers (see diffChanges). */
function matches(a: ArrayLike<number>, b: ArrayLike<number>): [number, number][] {
  let pre = 0
  while (pre < a.length && pre < b.length && a[pre] === b[pre]) pre++
  let suf = 0
  while (suf < a.length - pre && suf < b.length - pre && a[a.length - 1 - suf] === b[b.length - 1 - suf]) suf++
  const A = Array.prototype.slice.call(a, pre, a.length - suf) as number[]
  const B = Array.prototype.slice.call(b, pre, b.length - suf) as number[]
  const out: [number, number][] = []
  for (let i = 0; i < pre; i++) out.push([i, i])
  const mid = myers(A, B)
  for (const [i, j] of mid) out.push([i + pre, j + pre])
  for (let k = suf; k > 0; k--) out.push([a.length - k, b.length - k])
  return out
}

function myers(a: number[], b: number[]): [number, number][] {
  const n = a.length
  const m = b.length
  if (n === 0 || m === 0) return []
  const max = n + m
  const off = max + 1
  const v = new Int32Array(2 * max + 3)
  const trace: Int32Array[] = []
  const LIMIT = 2000 // the trace costs ~LIMIT² ints (16 MB here); beyond that show one big conflict
  let found = -1
  outer: for (let d = 0; d <= max; d++) {
    if (d > LIMIT) return [] // pathological: treat as full replacement
    trace.push(v.slice(off - d - 1, off + d + 2))
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && v[off + k - 1] < v[off + k + 1]) ? v[off + k + 1] : v[off + k - 1] + 1
      let y = x - k
      while (x < n && y < m && a[x] === b[y]) {
        x++
        y++
      }
      v[off + k] = x
      if (x >= n && y >= m) {
        found = d
        break outer
      }
    }
  }
  const get = (d: number, k: number) => trace[d][k + d + 1]
  const res: [number, number][] = []
  let x = n
  let y = m
  for (let d = found; d >= 0; d--) {
    const k = x - y
    const prevK = k === -d || (k !== d && get(d, k - 1) < get(d, k + 1)) ? k + 1 : k - 1
    const prevX = d === 0 ? 0 : get(d, prevK)
    const prevY = d === 0 ? 0 : prevX - prevK
    while (x > prevX && y > prevY) {
      x--
      y--
      res.push([x, y])
    }
    x = prevX
    y = prevY
  }
  return res.reverse()
}

export function diffChanges(a: string[], b: string[]): Change[] {
  // one number per distinct line: Myers compares lines up to (N+M)·D times, and two equal strings
  // are compared character by character
  const ids = new Map<string, number>()
  const id = (l: string) => {
    let n = ids.get(l)
    if (n === undefined) ids.set(l, (n = ids.size))
    return n
  }
  const ms = matches(Int32Array.from(a, id), Int32Array.from(b, id))
  const out: Change[] = []
  let ai = 0
  let bi = 0
  for (const [i, j] of [...ms, [a.length, b.length] as [number, number]]) {
    if (i > ai || j > bi) out.push({ aStart: ai, aEnd: i, bStart: bi, bEnd: j })
    ai = i + 1
    bi = j + 1
  }
  return out
}

export type Resolution = 'ours' | 'theirs' | 'ours+theirs' | 'theirs+ours' | 'base' | 'custom' | null

export type Chunk =
  | { kind: 'same'; lines: string[] }
  | { kind: 'auto'; side: 'ours' | 'theirs' | 'both'; base: string[]; lines: string[] }
  | {
      kind: 'conflict'
      base: string[]
      ours: string[]
      theirs: string[]
      resolution: Resolution
      custom: string
    }

export function merge3(baseText: string, oursText: string, theirsText: string): Chunk[] {
  const base = splitLines(baseText)
  const ours = splitLines(oursText)
  const theirs = splitLines(theirsText)
  const changes = [
    ...diffChanges(base, ours).map((c) => ({ ...c, side: 0 })),
    ...diffChanges(base, theirs).map((c) => ({ ...c, side: 1 })),
  ].sort((x, y) => x.aStart - y.aStart || x.side - y.side)

  const chunks: Chunk[] = []
  let pos = 0
  let i = 0
  while (i < changes.length) {
    const group = [changes[i]]
    let s = changes[i].aStart
    let e = changes[i].aEnd
    i++
    while (i < changes.length && changes[i].aStart <= e) {
      // overlapping or touching → same region (conservative, like diff3)
      group.push(changes[i])
      e = Math.max(e, changes[i].aEnd)
      i++
    }
    if (s > pos) chunks.push({ kind: 'same', lines: base.slice(pos, s) })
    const sideRange = (side: number, src: string[]) => {
      const cs = group.filter((c) => c.side === side)
      if (!cs.length) return base.slice(s, e)
      const first = cs[0]
      const last = cs[cs.length - 1]
      return src.slice(first.bStart - (first.aStart - s), last.bEnd + (e - last.aEnd))
    }
    const hasO = group.some((c) => c.side === 0)
    const hasT = group.some((c) => c.side === 1)
    const o = sideRange(0, ours)
    const t = sideRange(1, theirs)
    const b = base.slice(s, e)
    if (hasO && !hasT) chunks.push({ kind: 'auto', side: 'ours', base: b, lines: o })
    else if (hasT && !hasO) chunks.push({ kind: 'auto', side: 'theirs', base: b, lines: t })
    else if (o.join('') === t.join('')) chunks.push({ kind: 'auto', side: 'both', base: b, lines: o })
    else chunks.push({ kind: 'conflict', base: b, ours: o, theirs: t, resolution: null, custom: '' })
    pos = e
  }
  if (pos < base.length) chunks.push({ kind: 'same', lines: base.slice(pos) })
  return chunks
}

/** Terminate the last line, so a following block doesn't get glued onto it. */
const nl = (arr: string[], eol = '\n') => (arr.length && !arr[arr.length - 1].endsWith('\n') ? [...arr.slice(0, -1), arr[arr.length - 1] + eol] : arr)

/** The file's line ending: CRLF when most of its lines end so. */
function lineEnding(chunks: Chunk[]): string {
  let crlf = 0
  let lf = 0
  for (const c of chunks) {
    for (const l of c.kind === 'conflict' ? [...c.ours, ...c.theirs] : c.lines) {
      if (l.endsWith('\r\n')) crlf++
      else if (l.endsWith('\n')) lf++
    }
  }
  return crlf > lf ? '\r\n' : '\n'
}

/** `eol`: the line ending for the markers and for added newlines (typed text always has LF). */
export function resolvedLines(c: Extract<Chunk, { kind: 'conflict' }>, oursLabel = 'ours', theirsLabel = 'theirs', eol = '\n'): string[] {
  switch (c.resolution) {
    case 'ours':
      return c.ours
    case 'theirs':
      return c.theirs
    case 'ours+theirs':
      return [...nl(c.ours, eol), ...c.theirs]
    case 'theirs+ours':
      return [...nl(c.theirs, eol), ...c.ours]
    case 'base':
      return c.base
    case 'custom':
      return splitLines(c.custom).map((l) => (eol !== '\n' && l.endsWith('\n') && !l.endsWith(eol) ? l.slice(0, -1) + eol : l))
    default: {
      return [`<<<<<<< ${oursLabel}${eol}`, ...nl(c.ours, eol), `=======${eol}`, ...nl(c.theirs, eol), `>>>>>>> ${theirsLabel}${eol}`]
    }
  }
}

export function buildResult(chunks: Chunk[], oursLabel?: string, theirsLabel?: string): string {
  const eol = lineEnding(chunks)
  return chunks
    .map((c, i) => {
      if (c.kind !== 'conflict') return c.lines.join('')
      const lines = resolvedLines(c, oursLabel, theirsLabel, eol)
      // text typed without a final newline must not run into the next line; at the end of the
      // file it stays as typed
      return (i < chunks.length - 1 ? nl(lines, eol) : lines).join('')
    })
    .join('')
}
