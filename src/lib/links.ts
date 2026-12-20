import type { IssueLinks } from './api'

/** A piece of a commit message: plain text, or text that links to `url`. */
export interface Segment {
  text: string
  url?: string
}

/** A repository's own tracker references: `pattern` (a regular expression, e.g. `[A-Z]+-\d+`) and
 *  `url`, where `$0` is the whole match and `$1`…`$9` its groups. */
export interface TrackerLink {
  pattern: string
  url: string
}

interface Match {
  start: number
  end: number
  url: string
}

// a web address, up to whitespace or a character that can't end one; trailing punctuation is the
// sentence's, not the address's
const URL_RE = /\bhttps?:\/\/[^\s<>"'`]+/gi
const TRAILING = '.,;:!?)]}'
// #123 / !123 on their own, after a space, a bracket or nothing: not `abc#1`, `&#123;`, `a!=!2`, a
// URL's fragment (URLs come first), nor a decimal (`#1.5`)
const ISSUE_RE = /(^|[\s([{])#(\d+)\b(?!\.\d)/g
const MR_RE = /(^|[\s([{])!(\d+)\b(?!\.\d)/g

function urls(text: string): Match[] {
  const out: Match[] = []
  for (const m of text.matchAll(URL_RE)) {
    let url = m[0]
    // drop trailing punctuation one character at a time, but keep a closing bracket that has its
    // opening one in the address (Wikipedia-style links: `a_(b)`)
    const open = url.split('(').length - 1
    let close = url.split(')').length - 1
    while (TRAILING.includes(url.at(-1)!) && !(url.endsWith(')') && open >= close)) {
      if (url.endsWith(')')) close--
      url = url.slice(0, -1)
    }
    if (url.length > 'https://'.length) out.push({ start: m.index!, end: m.index! + url.length, url })
  }
  return out
}

function numbered(text: string, re: RegExp, template: string): Match[] {
  const out: Match[] = []
  for (const m of text.matchAll(re)) {
    const start = m.index! + m[1].length
    out.push({ start, end: start + 1 + m[2].length, url: template.replaceAll('{n}', m[2]) })
  }
  return out
}

/** The tracker's matches, without empty ones; an invalid pattern links nothing. */
function tracker(text: string, t: TrackerLink): Match[] {
  if (!t.pattern.trim() || !t.url.trim()) return []
  let re: RegExp
  try {
    re = new RegExp(t.pattern, 'g')
  } catch {
    return []
  }
  const out: Match[] = []
  for (const m of text.matchAll(re)) {
    if (!m[0]) continue
    const url = t.url.replace(/\$(\d)/g, (_, d: string) => encodeURIComponent(m[Number(d)] ?? ''))
    out.push({ start: m.index!, end: m.index! + m[0].length, url })
  }
  return out
}

/**
 * Split `text` into plain and linked pieces: web addresses, `#123` (and GitLab's `!123`) as `issues`
 * says, and the repository's tracker references. Where two overlap, the one that starts first wins,
 * then web addresses, the tracker, issue numbers in that order.
 */
export function linkify(text: string, issues: IssueLinks | null, own: TrackerLink | null): Segment[] {
  const found: Match[] = [
    ...urls(text),
    ...(own ? tracker(text, own) : []),
    ...(issues?.issue ? numbered(text, ISSUE_RE, issues.issue) : []),
    ...(issues?.mergeRequest ? numbered(text, MR_RE, issues.mergeRequest) : []),
  ]
  // stable: on the same start, the order above decides
  found.sort((a, b) => a.start - b.start)
  const out: Segment[] = []
  let at = 0
  for (const m of found) {
    if (m.start < at) continue
    if (m.start > at) out.push({ text: text.slice(at, m.start) })
    out.push({ text: text.slice(m.start, m.end), url: m.url })
    at = m.end
  }
  if (at < text.length) out.push({ text: text.slice(at) })
  return out
}
