// The README's clip, media/worktree.svg: a worktree from start to finish, as an animated SVG drawn
// in code. The names, commits and files are git/git's and the demo worktree's (setup.sh), read
// through the IPC bridge as the app reads them; the labels are the app's own (src/lib/i18n/en).
//   1. New Worktree from the repository's menu: git-doc-push appears under git in the sidebar
//   2. Review: its 4 commits and 2 changed files, each ticked off as read
//   3. Finish Worktree: squash into master, then remove the worktree and its branch
//   4. The Log of master with the new commit on top; the worktree is gone from the sidebar
// Run: bun scripts/media/clip.ts (after setup.sh); no browser needed. The SVG is text and animates
// with CSS, which GitHub plays in a README.
import { writeFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import type { Commit } from '../../src/lib/bindings/Commit'
import type { CompareFiles } from '../../src/lib/bindings/CompareFiles'
import { icons, type IconName } from '../../src/lib/icons'
import { call, gitRepo as repo, mediaDir, out, startBridge } from './common'

const worktree = join(mediaDir, 'git-doc-push')
const branch = 'doc/push-refspec-examples'

// ───── geometry and the app's light theme ─────
const W = 1000
const H = 440
const SIDE = 230
const PERIOD = 20 // seconds for one loop
const theme = {
  bg: '#f7f8fa',
  bg2: '#ffffff',
  sel: '#d4e2ff',
  border: '#ebecf0',
  border2: '#c9ccd6',
  fg: '#1e1f22',
  fg2: '#5a5d63',
  fg3: '#63666d',
  accent: '#2f6ee9',
  accentText: '#2458c6',
  graph: '#8a8f98',
  green: '#256b30',
}
const FONT = `-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif`
const MONO = `ui-monospace, SFMono-Regular, Menlo, monospace`

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
/** cut `s` to about `px` wide at 13 px (an average glyph is ~6.8 px; the picture has no text metrics) */
const fit = (s: string, px: number) => (s.length * 6.8 <= px ? s : s.slice(0, Math.max(1, Math.floor(px / 6.8) - 1)) + '…')
const text = (x: number, y: number, s: string, attrs = '') => `<text x="${x}" y="${y}" ${attrs}>${esc(s)}</text>`

/** a text after an icon of the app */
const iconText = (x: number, y: number, name: IconName, color: string, s: string, attrs: string) =>
  `<path transform="translate(${x} ${y - 11.5}) scale(.6)" d="${icons[name].join('')}" fill="none" stroke="${color}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>` +
  text(x + 18, y, s, attrs)

// ───── animation: keyframes over the loop, as CSS ─────
const css: string[] = []
let keyId = 0
/** an animation for an element: `frames` are [percent of the loop, css declarations] */
function animate(frames: [number, string][]): string {
  const name = `k${++keyId}`
  css.push(`@keyframes ${name}{${frames.map(([p, d]) => `${p}%{${d}}`).join('')}}`)
  css.push(`.${name}{animation:${name} ${PERIOD}s linear infinite}`)
  return name
}
/** visible from `from` to `to` (percent of the loop), fading in and out over 1.5% */
const shown = (from: number, to: number) =>
  animate([
    [0, `opacity:${from <= 0 ? 1 : 0}`],
    [Math.max(0, from - 1.5), `opacity:${from <= 0 ? 1 : 0}`],
    [from, 'opacity:1'],
    [to, 'opacity:1'],
    [Math.min(100, to + 1.5), `opacity:${to >= 100 ? 1 : 0}`],
    [100, `opacity:${to >= 100 ? 1 : 0}`],
  ])
const during = (from: number, to: number, svg: string) => `<g class="${shown(from, to)}">${svg}</g>`

// ───── the timeline (percent of the loop) ─────
const T = {
  menu: 5, // the repository's menu opens
  created: 10, // New Worktree clicked: the worktree is there
  review: 13, // Review opens
  tick1: 24,
  tick2: 33,
  finish: 42, // Finish… clicked
  squash: 50, // Squash picked
  done: 60, // Continue clicked
  log: 64, // master's Log with the new commit
}

// ───── the sidebar ─────
const ROW_H = 46
function sidebar(): string {
  const repoRow = (y: number, name: string, br: string, attrs = '') =>
    `<g ${attrs}>${text(18, y + 18, name, `font-weight="500" fill="${theme.fg}"`)}${iconText(18, y + 36, 'branch', theme.fg2, br, `font-family="${MONO}" font-size="11.5" fill="${theme.fg2}"`)}</g>`
  const head =
    text(18, 28, 'WORKSPACE', `font-size="10.5" letter-spacing=".6" fill="${theme.fg3}"`) +
    text(18, 48, 'Open source', `font-weight="600" fill="${theme.fg}"`)
  const y0 = 70
  // the worktree row, under git, while it exists; the repositories below move down to make room
  const below = animate([
    [0, 'transform:translateY(0)'],
    [T.created - 1, 'transform:translateY(0)'],
    [T.created, `transform:translateY(${ROW_H}px)`],
    [T.done + 2, `transform:translateY(${ROW_H}px)`],
    [T.done + 4, 'transform:translateY(0)'],
    [100, 'transform:translateY(0)'],
  ])
  const wt = during(
    T.created,
    T.done + 2,
    `<rect class="${shown(T.review, T.done)}" x="6" y="${y0 + ROW_H}" width="${SIDE - 12}" height="${ROW_H - 4}" rx="5" fill="${theme.sel}"/>` +
      iconText(30, y0 + ROW_H + 18, 'worktree', theme.accentText, 'git-doc-push', `fill="${theme.fg}"`) +
      iconText(30, y0 + ROW_H + 36, 'branch', theme.fg2, fit(branch, 120), `font-family="${MONO}" font-size="11.5" fill="${theme.fg2}"`) +
      text(SIDE - 34, y0 + ROW_H + 36, '↑4', `font-size="11.5" fill="${theme.accentText}"`),
  )
  const gitSel = `<rect class="${animate([
    [0, 'opacity:1'],
    [T.review - 1, 'opacity:1'],
    [T.review, 'opacity:0'],
    [T.done + 2, 'opacity:0'],
    [T.done + 3, 'opacity:1'],
    [100, 'opacity:1'],
  ])}" x="6" y="${y0}" width="${SIDE - 12}" height="${ROW_H - 4}" rx="5" fill="${theme.sel}"/>`
  return (
    `<rect width="${SIDE}" height="${H}" fill="${theme.bg}"/>${head}${gitSel}` +
    repoRow(y0, 'git', 'master') +
    wt +
    `<g class="${below}">${repoRow(y0 + ROW_H, 'git-scm.com', 'gh-pages')}${repoRow(y0 + 2 * ROW_H, 'gitgitgadget', 'main')}</g>` +
    // the repository's menu, with New Worktree
    during(
      T.menu,
      T.created - 1,
      `<rect x="120" y="${y0 + 22}" width="190" height="64" rx="6" fill="${theme.bg2}" stroke="${theme.border2}"/>` +
        text(134, y0 + 44, 'Open in Editor', `fill="${theme.fg2}"`) +
        `<rect x="124" y="${y0 + 54}" width="182" height="26" rx="4" fill="${theme.sel}"/>` +
        text(134, y0 + 72, 'New Worktree…', `fill="${theme.fg}"`),
    )
  )
}

// ───── the views on the right ─────
const X = SIDE + 20
const tabs = (repoName: string, br: string, active: string) =>
  text(X, 28, repoName, `font-weight="600" fill="${theme.fg}"`) +
  iconText(X + 120, 28, 'branch', theme.fg2, fit(br, 220), `font-family="${MONO}" font-size="12" fill="${theme.fg2}"`) +
  ['Commit', 'Log', 'Review', 'Finish…']
    .map((t, i) => {
      const x = X + 400 + i * 78
      return (
        text(x, 28, t, `fill="${t === active ? theme.fg : theme.fg2}" ${t === active ? 'font-weight="600"' : ''}`) +
        (t === active ? `<line x1="${x}" y1="38" x2="${x + t.length * 7.2}" y2="38" stroke="${theme.accent}" stroke-width="2"/>` : '')
      )
    })
    .join('')

function logView(commits: Commit[], newSubject: string | null): string {
  const rows = (newSubject ? [{ subject: newSubject, author: 'Ada Example', hash: '', fresh: true }] : []).concat(
    commits.map((c) => ({ subject: c.subject, author: c.author, hash: c.hash.slice(0, 8), fresh: false })),
  )
  const top = 66
  const R = 30
  const line = `<line x1="${X + 10}" y1="${top + R / 2}" x2="${X + 10}" y2="${top + rows.length * R}" stroke="${theme.graph}" stroke-width="1.6"/>`
  return (
    text(X + 28, top - 10, 'Subject', `font-size="11.5" fill="${theme.fg3}"`) +
    text(W - 230, top - 10, 'Author', `font-size="11.5" fill="${theme.fg3}"`) +
    line +
    rows
      .map((r, i) => {
        const y = top + i * R
        return (
          (r.fresh ? `<rect x="${SIDE}" y="${y}" width="${W - SIDE}" height="${R}" fill="${theme.sel}"/>` : '') +
          `<circle cx="${X + 10}" cy="${y + R / 2}" r="4" fill="${r.fresh ? theme.accent : theme.graph}" stroke="${theme.bg2}" stroke-width="1.5"/>` +
          text(X + 28, y + 20, fit(r.subject, (i === 0 ? W - 345 : W - 250) - X - 28), `fill="${theme.fg}"`) +
          (i === 0 ? text(W - 330, y + 20, '◇ master', `font-size="12" fill="${theme.green}"`) : '') +
          text(W - 230, y + 20, fit(r.author, 130), `fill="${theme.fg2}"`) +
          text(W - 90, y + 20, r.hash, `font-family="${MONO}" font-size="12" fill="${theme.fg3}"`)
        )
      })
      .join('')
  )
}

function reviewView(subjects: string[], files: string[]): string {
  const top = 66
  const commits = subjects
    .map(
      (s, i) =>
        text(X, top + 16 + i * 24, fit(s, 560), `fill="${theme.fg}"`) +
        text(W - 120, top + 16 + i * 24, 'Ada Example', `font-size="12" fill="${theme.fg2}"`),
    )
    .join('')
  const fy = top + 16 + subjects.length * 24 + 28
  const ticks = [T.tick1, T.tick2]
  const fileRows = files
    .map((f, i) => {
      const y = fy + 18 + i * 28
      const box = `<rect x="${X}" y="${y - 12}" width="14" height="14" rx="3" fill="${theme.bg2}" stroke="${theme.border2}"/>`
      const tick = during(
        ticks[i],
        T.done,
        `<rect x="${X}" y="${y - 12}" width="14" height="14" rx="3" fill="${theme.accent}"/><path d="M${X + 3} ${y - 5}l3 3l5-6" stroke="#fff" stroke-width="2" fill="none"/>`,
      )
      const name = f.split('/').pop()!
      return (
        box +
        tick +
        text(X + 24, y, name, `fill="${theme.accentText}"`) +
        text(X + 34 + name.length * 7, y, f.slice(0, -name.length - 1), `font-size="12" fill="${theme.fg3}"`)
      )
    })
    .join('')
  const viewed = (n: number, from: number, to: number) =>
    during(from, to, text(X + 250, fy, `${n}/${files.length} viewed`, `font-size="12" fill="${theme.fg2}"`))
  return (
    text(X, top - 10, `Review: ${branch} since it forked from origin/master`, `font-size="12" fill="${theme.fg2}"`) +
    commits +
    text(X, fy, 'CHANGED FILES', `font-size="11" letter-spacing=".5" font-weight="600" fill="${theme.fg3}"`) +
    viewed(0, T.review, T.tick1) +
    viewed(1, T.tick1, T.tick2) +
    viewed(2, T.tick2, T.done) +
    fileRows
  )
}

function finishDialog(count: number): string {
  const x = SIDE + 60
  const y = 70
  const w = 620
  const radio = (cy: number, label: string, on: number) =>
    `<circle cx="${x + 30}" cy="${cy - 4}" r="6" fill="${theme.bg2}" stroke="${theme.border2}"/>` +
    (on ? during(on, T.done, `<circle cx="${x + 30}" cy="${cy - 4}" r="3.5" fill="${theme.accent}"/>`) : '') +
    text(x + 44, cy, label, `fill="${theme.fg}"`)
  const check = (cy: number, label: string) =>
    `<rect x="${x + 24}" y="${cy - 11}" width="13" height="13" rx="3" fill="${theme.accent}"/><path d="M${x + 27} ${cy - 5}l3 3l5-6" stroke="#fff" stroke-width="2" fill="none"/>` +
    text(x + 44, cy, label, `fill="${theme.fg}"`)
  // Merge is picked until Squash is clicked
  const mergeOn = `<circle class="${shown(T.finish, T.squash - 1.5)}" cx="${x + 30}" cy="${y + 112}" r="3.5" fill="${theme.accent}"/>`
  return (
    `<rect x="${SIDE}" y="0" width="${W - SIDE}" height="${H}" fill="#000" opacity=".18"/>` +
    `<rect x="${x}" y="${y}" width="${w}" height="290" rx="10" fill="${theme.bg2}" stroke="${theme.border2}"/>` +
    text(x + 20, y + 32, 'Finish Worktree git-doc-push', `font-weight="600" font-size="14" fill="${theme.fg}"`) +
    text(x + 20, y + 62, fit(`Land ${branch} (${count} commits not on master) on the target branch:`, w - 40), `fill="${theme.fg2}"`) +
    text(x + 20, y + 90, 'Method', `font-size="12" fill="${theme.fg3}"`) +
    radio(y + 116, 'Merge', 0) +
    mergeOn +
    radio(y + 142, 'Squash', T.squash) +
    radio(y + 168, 'Rebase then fast-forward', 0) +
    check(y + 204, 'Then remove the worktree (git worktree remove)') +
    check(y + 230, `Then delete branch ${branch}`) +
    `<rect x="${x + w - 120}" y="${y + 248}" width="100" height="30" rx="6" fill="${theme.accent}"/>` +
    text(x + w - 104, y + 268, 'Continue…', `fill="#fff"`)
  )
}

// ───── the pointer ─────
type At = [number, number, number] // [percent, x, y]
function pointer(path: At[], clicks: At[]): string {
  const move = animate(path.map(([p, x, y]) => [p, `transform:translate(${x}px,${y}px)`]))
  const rings = clicks
    .map(
      ([p, x, y]) =>
        `<circle class="${animate([
          [0, 'opacity:0;r:2px'],
          [p - 0.1, 'opacity:0;r:2px'],
          [p, 'opacity:.5;r:3px'],
          [p + 2.5, 'opacity:0;r:14px'],
          [100, 'opacity:0;r:14px'],
        ])}" cx="${x}" cy="${y}" fill="${theme.accent}"/>`,
    )
    .join('')
  const arrow = `<path d="M0 0L0 16L4.5 12L7.5 18.5L10 17.4L7 11L12.5 11Z" fill="#1e1f22" stroke="#fff" stroke-width="1.2"/>`
  return `${rings}<g class="${move}">${arrow}</g>`
}

// ───── put it together ─────
const children = [await startBridge()]
try {
  const master = await call<Commit[]>('log', {
    repo,
    query: { skip: 0, limit: 10, branches: ['refs/heads/master'], firstParent: true, order: 'topo' },
  })
  const subjects = await call<string[]>('incoming_subjects', { repo, from: 'refs/heads/master', to: `refs/heads/${branch}` })
  const files = (
    await call<CompareFiles>('compare_files', { repo: worktree, a: 'origin/master', b: 'HEAD', mode: 'merge-base' })
  ).files.map((f) => f.path)
  if (subjects.length !== 4 || files.length !== 2) throw new Error(`run setup.sh again: ${subjects.length} commits, ${files.length} files`)
  // oldest first; a squash commit takes the first one's subject
  const squashed = subjects[0]
  const fy = 66 + 16 + subjects.length * 24 + 28 // the Review's file list (see reviewView)
  const path: At[] = [
    [0, 700, 300],
    [3, 120, 88],
    [T.menu, 120, 88], // right-click git
    [T.created - 3, 200, 140],
    [T.created - 1, 200, 140], // New Worktree…
    [T.review - 1, 724, 28],
    [T.review, 724, 28], // Review
    [T.tick1 - 3, X + 7, fy + 11],
    [T.tick1, X + 7, fy + 11],
    [T.tick2 - 3, X + 7, fy + 39],
    [T.tick2, X + 7, fy + 39],
    [T.finish - 3, 960, 28],
    [T.finish, 960, 28], // Finish…
    [T.squash - 3, SIDE + 90, 70 + 138],
    [T.squash, SIDE + 90, 70 + 138], // Squash
    [T.done - 3, SIDE + 60 + 570, 70 + 263],
    [T.done, SIDE + 60 + 570, 70 + 263], // Continue…
    [T.log + 8, 700, 360],
    [100, 700, 360],
  ]
  const clicks = path.filter(([p]) => [T.menu, T.created - 1, T.review, T.tick1, T.tick2, T.finish, T.squash, T.done].includes(p))
  const body =
    `<rect width="${W}" height="${H}" rx="10" fill="${theme.bg2}" stroke="${theme.border}"/>` +
    // 1. git's Log, before
    during(0, T.review - 1, tabs('git', 'master', 'Log') + logView(master.slice(0, 11), null)) +
    // 2.–3. the worktree: Review, then Finish
    during(T.review, T.done, tabs('git-doc-push', branch, 'Review') + reviewView(subjects, files)) +
    during(T.finish, T.done, finishDialog(subjects.length)) +
    // 4. git's Log, after: the squashed commit on master
    during(T.done + 1.5, 100, tabs('git', 'master', 'Log') + logView(master.slice(0, 10), squashed)) +
    `<line x1="${SIDE}" y1="0" x2="${SIDE}" y2="${H}" stroke="${theme.border}"/>` +
    sidebar() +
    pointer(path, clicks)
  // the body first: drawing it is what adds the animations to `css`
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" font-family="${FONT}" font-size="13">
<title>A worktree from start to finish in Stashwick: create it, review its changes, squash it into master and remove it</title>
<style>${css.join('')}</style>
${body}
</svg>
`
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, 'worktree.svg'), svg)
  console.log(`media/worktree.svg (${Math.round(svg.length / 1024)} KB)`)
} finally {
  for (const c of children) c.kill()
}
