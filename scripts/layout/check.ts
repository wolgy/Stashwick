// Finds controls and text the UI loses when there is a lot of data or a small window: opens every
// dialog, menu, panel and view (scenes.ts) on made-up repositories with many branches, files and long
// names (repos.ts), in the smallest window the app allows and its default size, and in German (long
// words), and checks each for buttons out of reach and text cut off or running out (audit.ts). At the
// default size, in the light and the dark theme, also for text hard to read on its background, with
// the mouse over each kind of row and button too (contrast.ts).
//   bun scripts/layout/check.ts                    all of it; exit code 1 when there are problems
//   bun scripts/layout/check.ts --only 'menu:'     the scenes whose name contains this
//   bun scripts/layout/check.ts --webkit           in WebKit, as on macOS and Linux (once: bunx playwright install webkit)
//   bun scripts/layout/check.ts --pictures         keeps a picture of every scene, not only of those with a problem
//   bun scripts/layout/check.ts --self-test        puts two bugs in the page and expects both to be found
// Writes report.md, report.json and a picture of each scene with a problem to $LAYOUT_DIR/out.
// The app runs in a headless browser on the IPC bridge, as for the README's pictures (scripts/media).
import type { ChildProcess } from 'node:child_process'
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { parseArgs } from 'node:util'
import { chromium, webkit, type Page } from 'playwright'
import { devUrl, mockTauri, root, startBridge, startVite } from '../media/common'
import { audit, PROBLEMS, type Finding } from './audit'
import { contrast, HOVERED, hoverPoints } from './contrast'
import { big, conflicted, gitEnv, layoutDir, longName, makeRepos, many } from './repos'
import { args, scenes, type AppModules, type Scene } from './scenes'

const { values: flags } = parseArgs({
  options: { only: { type: 'string' }, webkit: { type: 'boolean' }, 'self-test': { type: 'boolean' }, pictures: { type: 'boolean' } },
})
const { only, 'self-test': selfTest } = flags
const engine = flags.webkit ? webkit : chromium

const window = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8')).app.windows[0]
const small = { width: window.minWidth, height: window.minHeight }
const normal = { width: window.width, height: window.height }
/** `looks`: what is checked; colours don't depend on the size or the language, nor the layout on the theme */
interface Run {
  name: string
  size: typeof small
  language: string
  theme: 'light' | 'dark'
  looks: ('layout' | 'contrast')[]
}
const runs: Run[] = selfTest
  ? [{ name: 'self-test', size: small, language: 'en', theme: 'light', looks: ['layout', 'contrast'] }]
  : [
      { name: 'smallest', size: small, language: 'en', theme: 'light', looks: ['layout'] },
      { name: 'default', size: normal, language: 'en', theme: 'light', looks: ['layout', 'contrast'] },
      { name: 'default-dark', size: normal, language: 'en', theme: 'dark', looks: ['contrast'] },
      { name: 'smallest-de', size: small, language: 'de', theme: 'light', looks: ['layout'] },
    ]

if (only !== undefined && !scenes.some((s) => s.name.includes(only)))
  throw new Error(`--only ${only}: no scene has this in its name (see scenes.ts)`)

makeRepos()
const out = join(layoutDir, 'out')
rmSync(out, { recursive: true, force: true })
mkdirSync(out, { recursive: true })

const manyRepos = readdirSync(many).map((d) => join(many, d))
const config = ({ language, theme }: Run) => ({
  workspaces: [
    {
      id: 'w0',
      name: longName,
      repos: [big, conflicted, ...manyRepos],
      sections: Array.from({ length: 12 }, (_, i) => ({ id: `s${i}`, name: i ? `Section ${i}` : longName })),
      sectionOf: Object.fromEntries(manyRepos.map((r, i) => [r, `s${i % 12}`])),
    },
    ...Array.from({ length: 24 }, (_, i) => ({ id: `w${i + 1}`, name: i ? `Workspace ${i}` : `${longName} (old)`, repos: [] })),
  ],
  activeWorkspace: 'w0',
  activeRepo: big,
  settings: { theme, language, logTagLabels: true, logCompactLabels: false, findEditors: false, watchFiles: false },
})

type Result = Finding & { scene: string; run: string; picture: string }
const results: Result[] = []
const failures: string[] = []
const children: ChildProcess[] = []
try {
  Object.assign(process.env, gitEnv)
  children.push(await startBridge())
  children.push(await startVite())
  const browser = await engine.launch()
  for (const run of runs) {
    const page = await browser.newPage({ viewport: run.size })
    let current = 'start' // the scene a page error is reported with; it may come from the one before
    page.on('pageerror', (e) => failures.push(`${run.name}: ${current}: page error: ${e.message}\n${e.stack ?? ''}`))
    await mockTauri(page, config(run), many)
    await page.goto(devUrl)
    await page.evaluate(loadModules)
    if (selfTest)
      await page.addStyleTag({
        content:
          '.dialog { max-height: none !important } .content { overflow: visible !important } .dialog .title { color: #999 !important }',
      })
    for (const scene of scenes) {
      if (selfTest ? scene.name !== 'dialog: scan folder' : only && !scene.name.includes(only)) continue
      current = scene.name
      try {
        await check(page, scene, run)
      } catch (e) {
        // a scene that no longer opens is a failure of this script, not a pass
        failures.push(`${run.name}: ${scene.name}: ${String(e).split('\n')[0]}`)
        await page.screenshot({ path: join(out, `failed ${run.name} ${fileName(scene)}.png`) })
      }
    }
    await page.close()
  }
  await browser.close()
} finally {
  for (const c of children) c.kill()
}

const problems = results.filter((r) => PROBLEMS.includes(r.kind))
if (selfTest) {
  const expected = {
    'the OK button out of reach': problems.some((r) => r.kind === 'cut' && r.where.includes('button.ok')),
    'the faint title': problems.some((r) => r.kind === 'faint' && r.where.endsWith('.title')),
  }
  for (const [bug, seen] of Object.entries(expected)) console.log(`self-test: ${bug} was ${seen ? 'found' : 'NOT found: FAILED'}`)
  process.exitCode = Object.values(expected).every(Boolean) ? 0 : 1
} else {
  writeFileSync(join(out, 'report.json'), JSON.stringify(results, null, 1))
  writeFileSync(join(out, 'report.md'), report())
  console.log(report())
  console.log(`\n${out}/report.md, with pictures`)
  process.exitCode = problems.length || failures.length ? 1 : 0
}

// ───────── in the page ─────────

/** window.__layout: the running app's own modules (Vite serves each once), and what scenes.ts drives them with */
async function loadModules() {
  const load = (path: string) => import(/* @vite-ignore */ path)
  const [store, actions, sync, wt, menus, { api }, { t }] = await Promise.all(
    ['store.svelte', 'actions', 'syncActions', 'worktreeActions', 'menus', 'api', 'i18n/index'].map((m) => load(`/src/lib/${m}.ts`)),
  )
  const until = async (selector: string) => {
    for (const end = Date.now() + 8000; !document.querySelector(selector); await new Promise((r) => setTimeout(r, 20)))
      if (Date.now() > end) throw new Error(`${selector} didn't appear`)
  }
  const menu = (selector: string, left = false) => {
    const e = document.querySelector(selector)
    if (!e) throw new Error(`no ${selector}`)
    e.scrollIntoView({ block: 'nearest' })
    const { x, y, width, height } = e.getBoundingClientRect()
    const at = { bubbles: true, cancelable: true, clientX: x + Math.min(width / 2, 60), clientY: y + height / 2 }
    e.dispatchEvent(new MouseEvent(left ? 'click' : 'contextmenu', at))
  }
  const item = async (key: string) => {
    await until('.menu .item')
    const e = [...document.querySelectorAll<HTMLElement>('.menu .item')].find((i) => i.querySelector('.grow')?.textContent === t(key))
    if (!e) throw new Error(`no menu item ${key}`)
    e.click()
  }
  const ref = (name: string, kind?: string) => {
    const b = store.app.branches.find((x: { name: string; kind: string }) => x.name === name && (!kind || x.kind === kind))
    if (!b) throw new Error(`no branch or tag ${name}`)
    return b
  }
  const inLog = async (branch: string) => {
    const hash = ref(branch).hash
    actions.showInLog(hash)
    // the Log may reload while it opens: selected in 5 looks in a row
    for (let same = 0, end = Date.now() + 8000; same < 5; await new Promise((r) => setTimeout(r, 60))) {
      const shown = document.querySelector('.crow.sel') && document.querySelector('.details .kv .mono')?.textContent?.trim().slice(0, 12)
      same = shown && hash.startsWith(shown) ? same + 1 : 0
      if (Date.now() > end) throw new Error(`${branch} not selected in the Log`)
    }
  }
  Object.assign(globalThis, { __layout: { store, actions, sync, wt, menus, api, t, until, menu, item, ref, inLog } })
}

/** Close everything the last scene opened (every dialog cancelled), and go to the scene's repository and view. */
async function reset({ repo, view }: { repo: string; view: string }) {
  const { store, until } = (globalThis as any).__layout as AppModules
  const app = store.app
  const pause = () => new Promise((r) => setTimeout(r, 60))
  for (let i = 0; i < 5; i++) {
    while (app.dialog) store.answerDialog(null)
    await pause()
  }
  document.querySelector<HTMLElement>('.picker .back')?.click()
  document.querySelector<HTMLElement>('.modal-back')?.click()
  for (const tab of ['annotate', 'compare', 'overview'] as const) store.closeTab(tab)
  Object.assign(app, {
    menu: null,
    mergeFile: null,
    rebase: null,
    branchesOpen: false,
    settingsOpen: false,
    stashOpen: false,
    worktreesOpen: false,
    remotesOpen: false,
    consoleOpen: false,
    logFilter: store.logFilter(),
    toasts: [],
    view,
  })
  if (store.overlayOpen()) throw new Error('a new panel or dialog stays open: close it here, in reset()')
  app.config.settings.groupByDir = false
  if (app.config.activeRepo !== repo) await store.setActiveRepo(repo)
  await until(view === 'log' ? '.crow' : '.commitview .files')
  // a diff open behind the dialogs and menus, whichever scenes ran before
  if (view === 'commit') document.querySelector<HTMLElement>('.commitview .file')?.click()
  await pause()
}

// ───────── a scene ─────────

function fileName(scene: Scene) {
  return scene.name.replace(/[^\w-]+/g, '-')
}

async function check(page: Page, scene: Scene, run: Run) {
  await page.mouse.move(0, 0)
  await page.evaluate(reset, { repo: scene.repo ?? big, view: scene.view ?? 'commit' })
  // not awaited: a flow ends only when its dialog is answered; an error before that is the scene's
  if (scene.open)
    await page.evaluate(
      `(() => { globalThis.__error = null; Promise.resolve().then(() => (${scene.open})(__layout, ${JSON.stringify(args)})).catch((e) => (globalThis.__error = String(e))) })()`,
    )
  await page
    .locator(scene.wait)
    .first()
    .waitFor({ timeout: 10000 })
    .catch(async (e) => {
      throw (await page.evaluate('globalThis.__error')) ?? e
    })
  await page.waitForTimeout(350) // the data it loads, and its last layout
  const part = scene.check ?? scene.wait
  const found: Finding[] = []
  if (run.looks.includes('layout')) found.push(...(await page.evaluate(audit, part)))
  if (run.looks.includes('contrast')) found.push(...(await faint(page, part)))
  const count = found.filter((f) => PROBLEMS.includes(f.kind)).length
  const picture = `${run.name} ${fileName(scene)}.png`
  if (count || flags.pictures) await page.screenshot({ path: join(out, picture) })
  results.push(...found.map((f) => ({ ...f, scene: scene.name, run: run.name, picture })))
  console.log(`${run.name}  ${scene.name}  ${count || 'ok'}`)
}

/** Text hard to read in `part`, as it is and with the mouse over one of each kind of row and button. */
async function faint(page: Page, part: string) {
  const { measured, found } = await page.evaluate(contrast, part)
  if (!measured) throw new Error('contrast: no text was measured')
  const within = HOVERED.split(', ')
  for (const { x, y } of await page.evaluate(hoverPoints, `:is(${part}) :is(${HOVERED})`)) {
    await page.mouse.move(x, y)
    const { found: hovered } = await page.evaluate(contrast, within.map((s) => `${s}:hover`).join())
    for (const f of hovered)
      if (!found.some((o) => o.where === f.where && o.detail === f.detail)) found.push({ ...f, detail: `${f.detail}, under the mouse` })
  }
  await page.mouse.move(0, 0)
  return found
}

/** What makes findings the same: one thing drawn over many dialogs, or one element of the page around every view. */
function cause(r: Result) {
  if (r.kind === 'faint') return `${r.where} ${r.detail}`
  return r.kind === 'covered' && !r.scene.startsWith('view:')
    ? r.detail
    : `${r.kind} ${r.where} ${r.scene.startsWith('view:') ? 'view' : r.scene}`
}

/** Problems, then notes, one entry per cause. */
function report() {
  const lines = (list: Result[]) =>
    [...Map.groupBy(list, (r) => cause(r)).values()].map((g) => {
      const scenes = [...new Set(g.map((r) => r.scene))].join(', ')
      const runs = [...Map.groupBy(g, (r) => r.run)].map(([run, [r]]) => `${run}: ${r.count > 1 ? `${r.count} like it, ` : ''}${r.detail}`)
      return `- ${scenes}: **${g[0].kind}** \`${g[0].where}\` “${g[0].text}”\n  ${runs.join('; ')}`
    })
  return [
    `# Layout check: ${problems.length} problems, ${results.length - problems.length} notes, ${failures.length} failures`,
    ...(failures.length ? ['\n## Failures: scenes that didn’t open', ...failures.map((f) => `- ${f}`)] : []),
    '\n## Problems',
    ...lines(problems),
    '\n## Notes: lists and forms that scroll sideways',
    ...lines(results.filter((r) => !PROBLEMS.includes(r.kind))),
  ].join('\n')
}
