// The README's screenshots, one per highlight, from the real UI on a real repository (git/git):
//   scripts/media/setup.sh           once: the clone and its worktrees, in /tmp/stashwick-media
//   bun scripts/media/shoot.ts       writes media/*.png
// It starts the IPC bridge (the app's commands without a window, src-tauri/src/bridge.rs) and the
// Vite dev server, opens the app in headless Chromium with tauri-mock.js in place of the Tauri
// window, and clicks through each scene as a user would.
import { type ChildProcess } from 'node:child_process'
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from 'playwright'
import sharp from 'sharp'
import { bridgeUrl, gitRepo as repo, mediaDir, out, root, start, startBridge } from './common'

const repos = [repo, join(mediaDir, 'git-scm.com'), join(mediaDir, 'gitgitgadget')]
const devUrl = 'http://localhost:5199'
/** the scene step that ran last, for a page error's report */
let lastStep = 'start'
const step = (s: string) => (lastStep = s)

const config = {
  workspaces: [{ id: 'oss', name: 'Open source', repos }],
  activeWorkspace: 'oss',
  activeRepo: repo,
  lastRepoByWorkspace: {},
  settings: { theme: 'light', logOrder: 'topo' },
}

/** Save the page as media/<name>.png; `height`: only the top of the page, in CSS px (a view that
 * fills only part of the window) */
async function shot(page: Page, name: string, height?: number, clip?: { x: number; y: number; width: number; height: number }) {
  await page.mouse.move(0, 0) // no hover and no tooltip in the picture
  await page.waitForTimeout(400) // the last layout and fade-ins
  // 256 colours: a UI has few, the text looks the same, and the file is about 60% smaller, which
  // matters because every regenerated picture stays in the repository's history
  const png = await sharp(
    await page.screenshot(clip ? { clip } : height ? { clip: { x: 0, y: 0, width: page.viewportSize()!.width, height } } : {}),
  )
    .png({ palette: true, colours: 256, dither: 0, compressionLevel: 9, effort: 10 })
    .toBuffer()
  writeFileSync(join(out, `${name}.png`), png)
  console.log(`media/${name}.png (${Math.round(png.length / 1024)} KB)`)
}

const children: ChildProcess[] = []
try {
  mkdirSync(out, { recursive: true })
  children.push(await startBridge())
  children.push(await start(['bunx', 'vite', '--port', '5199', '--strictPort'], root, /ready in/))

  const browser = await chromium.launch()
  const page = await browser.newPage({ viewport: { width: 1720, height: 900 }, deviceScaleFactor: 2 })
  page.on('pageerror', (e) =>
    console.error(`page error (after: ${lastStep}):`, e.message, '\n', e.stack?.split('\n').slice(0, 8).join('\n')),
  )
  await page.addInitScript({ content: `window.__MEDIA__ = ${JSON.stringify({ bridge: bridgeUrl, config })}` })
  await page.addInitScript({ content: readFileSync(join(import.meta.dir, 'tauri-mock.js'), 'utf8') })
  await page.goto(devUrl)
  try {
    await scenes(page)
  } catch (e) {
    await page.screenshot({ path: join(mediaDir, 'failed.png') })
    console.error(`failed; the page as it was: ${join(mediaDir, 'failed.png')}`)
    throw e
  }
  await browser.close()
} finally {
  for (const c of children) c.kill()
}

async function scenes(page: Page) {
  const sidebar = page.locator('.sidebar')
  // every repository's branch and status in the sidebar (a row shows … until it has them)
  await page.waitForFunction(() => !document.querySelector('.sidebar')?.textContent?.includes('…'), null, { timeout: 60000 })

  // 1. many repositories, one window: the workspace Overview
  await sidebar.getByText('Open source').click()
  await page.locator('.menu').getByText('Workspace Overview').click()
  await page.waitForTimeout(1500)
  await shot(page, 'overview', 340)

  // 2. a worktree per task: Review of everything it changed since it forked, files ticked off as read
  await page.getByRole('button', { name: 'Overview', exact: true }).click({ button: 'middle' }) // close its tab
  await sidebar.getByText('git-doc-push', { exact: true }).click()
  await page.getByRole('button', { name: 'Review', exact: true }).first().click()
  const file = (name: string) => page.getByText(name, { exact: true }).first()
  await file('push.adoc').waitFor()
  await file('push.adoc').click()
  await page.keyboard.press('v') // viewed
  await file('git-push.adoc').click()
  await page.waitForTimeout(1000)
  await shot(page, 'review')

  // 3. JetBrains-style tools: the 3-way merge tool on the worktree stopped in a merge
  await sidebar.getByText('git-fsmonitor-tests', { exact: true }).click()
  await page.getByRole('button', { name: 'Commit', exact: true }).first().click()
  step('commit view fsmonitor')
  await file('git-fsmonitor--daemon.adoc').dblclick()
  step('merge tool open')
  await page.waitForTimeout(1500)
  step('merge tool shot')
  await shot(page, 'merge-tool')
  step('merge tool cancel')
  await page.getByRole('button', { name: 'Cancel', exact: true }).click()
  step('sidebar doc')

  // 4. history edits: interactive rebase of the documentation branch, its fixup squashed into the
  // commit it fixes
  await sidebar.getByText('git-doc-push', { exact: true }).click()
  step('log')
  await page.getByRole('button', { name: 'Log', exact: true }).click()
  // the subject itself, matched from its start (the fixup's subject contains this one)
  await page
    .locator('.scroller .row .subject', { hasText: /^doc: push: show a refspec with a wildcard/ })
    .first()
    .click({ button: 'right' })
  await page.locator('.menu').getByText('Interactively Rebase from Here').click()
  // the fixup: up under the commit it fixes, then 'fixup' (Alt+↑ moves a row, F sets the action)
  const dialog = page.locator('.panel, .dialog, [role=dialog]').filter({ hasText: 'Interactively Rebase' }).first()
  await dialog.getByText(/^fixup! doc: push/).click()
  await page.keyboard.press('Alt+ArrowUp')
  await page.keyboard.press('Alt+ArrowUp')
  await page.keyboard.press('f')
  await page.waitForTimeout(600)
  const box = (await dialog.boundingBox())!
  await shot(page, 'rebase', undefined, { x: box.x - 12, y: box.y - 12, width: box.width + 24, height: box.height + 24 })
}
