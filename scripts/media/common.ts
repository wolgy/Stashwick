// What shoot.ts and clip.ts share: where the demo repositories are, and starting the IPC bridge (the
// app's commands without a window, src-tauri/src/bridge.rs) and other helper processes.
import { spawn, type ChildProcess } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from 'playwright'

export const root = join(import.meta.dir, '../..')
export const mediaDir = process.env.MEDIA_DIR ?? '/tmp/stashwick-media'
/** git/git and its two worktrees (see setup.sh) */
export const gitRepo = join(mediaDir, 'git')
export const out = join(root, 'media')
export const bridgeAddr = '127.0.0.1:7091'
export const bridgeUrl = `http://${bridgeAddr}`

/** Start `cmd`, and resolve once its output has `ready` in it. */
export function start(cmd: string[], cwd: string, ready: RegExp): Promise<ChildProcess> {
  return new Promise((resolve, reject) => {
    const p = spawn(cmd[0], cmd.slice(1), { cwd, stdio: ['ignore', 'pipe', 'pipe'] })
    const look = (b: Buffer) => ready.test(b.toString()) && resolve(p)
    p.stdout.on('data', look)
    p.stderr.on('data', look)
    p.on('exit', (code) => reject(new Error(`${cmd.join(' ')} exited with ${code}`)))
  })
}

export const startBridge = () =>
  start(['cargo', 'run', '-q', '--features', 'screenshots', '--bin', 'ipc-bridge', bridgeAddr], join(root, 'src-tauri'), /ipc bridge on/)

export const devUrl = 'http://localhost:5199'
export const startVite = () => start(['bunx', 'vite', '--port', '5199', '--strictPort'], root, /ready in/)

/** The page runs the app with `config` on the bridge, in place of the Tauri window (see tauri-mock.js);
 * the folder picker answers with `folder`. */
export async function mockTauri(page: Page, config: unknown, folder?: string) {
  await page.addInitScript({ content: `window.__MEDIA__ = ${JSON.stringify({ bridge: bridgeUrl, config, folder })}` })
  await page.addInitScript({ content: readFileSync(join(import.meta.dir, 'tauri-mock.js'), 'utf8') })
}

/** One of the app's commands, run by the bridge, as the app's frontend would call it. */
export async function call<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const res = await fetch(bridgeUrl, { method: 'POST', body: JSON.stringify({ cmd, args }) })
  const body = await res.json()
  if (!res.ok) throw new Error(`${cmd}: ${JSON.stringify(body)}`)
  return body as T
}
