// Finds controls and text the UI loses when there is a lot of data or a small window: opens every
// dialog, menu, panel and view (scenes.ts) on made-up repositories with many branches, files and long
// names (repos.ts), in the smallest window the app allows and its default size, and in German (long
// words), and checks each for buttons out of reach and text cut off or running out (audit.ts).
//   bun scripts/layout/check.ts                    all of it; exit code 1 when there are problems
//   bun scripts/layout/check.ts --only 'menu:'     the scenes whose name contains this
//   bun scripts/layout/check.ts --webkit           in WebKit, as on macOS and Linux (once: bunx playwright install webkit)
//   bun scripts/layout/check.ts --self-test        undoes a fixed bug in the page and expects it to be found
// Writes report.md, report.json and a picture of each scene with a finding to $LAYOUT_DIR/out.
// The app runs in a headless browser on the IPC bridge, as for the README's pictures (scripts/media).
import type { ChildProcess } from 'node:child_process'
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, webkit, type Page } from 'playwright'
import { bridgeUrl, root, start, startBridge } from '../media/common'
import { audit, PROBLEMS, type Finding } from './audit'
import { big, conflicted, gitEnv, layoutDir, longName, makeRepos, many } from './repos'
import { args, scenes, type AppModules, type Scene } from './scenes'

const option = (name: string) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : undefined)
const only = option('--only')
const selfTest = process.argv.includes('--self-test')
const engine = process.argv.includes('--webkit') ? webkit : chromium

const window = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8')).app.windows[0]
const small = { width: window.minWidth, height: window.minHeight }
const runs = selfTest
  ? [{ name: 'self-test', size: small, language: 'en' }]
  : [
      { name: 'smallest', size: small, language: 'en' },
      { name: 'default', size: { width: window.width, height: window.height }, language: 'en' },
      { name: 'smallest-de', size: small, language: 'de' },
    ]

if (process.argv.includes('--only') && !scenes.some((s) => only && s.name.includes(only)))
  throw new Error(`--only ${only ?? ''}: no scene has this in its name (see scenes.ts)`)

makeRepos()
const devUrl = 'http://localhost:5199'
const out = join(layoutDir, 'out')
rmSync(out, { recursive: true, force: true })
mkdirSync(out, { recursive: true })

const manyRepos = readdirSync(many).map((d) => join(many, d))
const config = (language: string) => ({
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
  settings: { theme: 'light', language, logTagLabels: true, logCompactLabels: false, findEditors: false, watchFiles: false },
})

type Result = Finding & { scene: string; run: string; picture: string }
const results: Result[] = []
const failures: string[] = []
const children: ChildProcess[] = []
try {
  Object.assign(process.env, gitEnv)
  children.push(await startBridge())
  children.push(await start(['bunx', 'vite', '--port', '5199', '--strictPort'], root, /ready in/))
  const browser = await engine.launch()
  for (const run of runs) {
    const page = await browser.newPage({ viewport: run.size })
    page.on('pageerror', (e) => failures.push(`${run.name}: page error: ${e.message}`))
    await page.addInitScript({ content: `window.__MEDIA__ = ${JSON.stringify({ bridge: bridgeUrl, config: config(run.language) })}` })
    await page.addInitScript({ content: readFileSync(join(root, 'scripts/media/tauri-mock.js'), 'utf8') })
    await page.addInitScript(pickFolder, many)
    await page.goto(devUrl)
    await page.evaluate(loadModules)
    if (selfTest) await page.addStyleTag({ content: '.dialog { max-height: none !important } .content { overflow: visible !important }' })
    for (const scene of scenes) {
      if (selfTest ? scene.name !== 'dialog: scan folder' : only && !scene.name.includes(only)) continue
      try {
        await check(page, scene, run.name)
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
  const ok = problems.some((r) => r.kind === 'cut' && r.where.includes('button.ok'))
  console.log(
    ok ? 'self-test passed: the OK button out of reach was found' : 'self-test FAILED: the OK button is out of reach and was not found',
  )
  process.exitCode = ok ? 0 : 1
} else {
  writeFileSync(join(out, 'report.json'), JSON.stringify(results, null, 1))
  writeFileSync(join(out, 'report.md'), report())
  console.log(report())
  console.log(`\n${out}/report.md, with pictures`)
  process.exitCode = problems.length || failures.length ? 1 : 0
}

// ───────── in the page ─────────

/** the folder picker answers with this folder */
function pickFolder(folder: string) {
  const tauri = (globalThis as any).__TAURI_INTERNALS__
  const invoke = tauri.invoke
  tauri.invoke = (cmd: string, a: unknown) => (cmd === 'plugin:dialog|open' ? Promise.resolve(folder) : invoke(cmd, a))
}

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
  Object.assign(app, {
    menu: null,
    mergeFile: null,
    rebase: null,
    annotate: null,
    compare: null,
    overview: false,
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

async function check(page: Page, scene: Scene, run: string) {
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
  const found = await page.evaluate(audit, scene.check ?? scene.wait)
  const picture = `${run} ${fileName(scene)}.png`
  await page.screenshot({ path: join(out, picture) })
  if (!found.some((f) => PROBLEMS.includes(f.kind)) && !process.argv.includes('--pictures')) rmSync(join(out, picture))
  results.push(...found.map((f) => ({ ...f, scene: scene.name, run, picture })))
  console.log(`${run}  ${scene.name}  ${found.filter((f) => PROBLEMS.includes(f.kind)).length || 'ok'}`)
}

/** What makes findings the same: one thing drawn over many dialogs, or one element of the page around every view. */
function cause(r: Result) {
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
