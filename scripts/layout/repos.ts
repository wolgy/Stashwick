// The repositories the layout check (check.ts) opens: made up, but no bigger than what people have.
// Many branches, tags, worktrees, stashes and remotes, long names without a space to break at, a
// commit with 400 files, a merge stopped on 30 conflicts, 60 repositories in a workspace.
// Everything is in $LAYOUT_DIR (default /tmp/stashwick-layout) and offline: the remotes' addresses
// don't exist. Made once, and again when this file changes.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

/** the content of the repositories: this file */
const version = String(Bun.hash(readFileSync(import.meta.path)))
export const layoutDir = process.env.LAYOUT_DIR ?? '/tmp/stashwick-layout'
/** the big repository; its checkout has 300 changed files */
export const big = join(layoutDir, 'big-repository')
/** a linked worktree of `big`, clean and 60 commits ahead of main: for Finish Worktree */
export const finishable = join(layoutDir, 'big-repository-finish-me')
/** stopped in a merge with 30 conflicts */
export const conflicted = join(layoutDir, 'conflicted')
/** one of them, with one commit on main: what the window's size alone does */
export const small = join(layoutDir, 'many', 'service-00')
/** a folder with 60 repositories */
export const many = join(layoutDir, 'many')

/** 103 characters, no space: a ticket number and its title, as issue trackers name branches */
export const longBranch = 'feature/PLAT-12345-make-the-checkout-service-retry-idempotent-payment-requests-after-a-gateway-timeout-v2'
/** a second one, with a linked worktree (`longWorktree`) */
export const otherBranch = longBranch.replace('feature', 'bugfix')
/** nowhere to break a line: some name things so */
export const longTag = `release_candidate_for_${longBranch.slice(8).replaceAll('-', '_')}`
export const longSubject =
  'Retry idempotent payment requests after a gateway timeout, and stop counting a timed-out attempt as a failed payment in the daily report, which made the support team call customers whose order had gone through'
const longDir = 'services/checkout-service/src/main/java/com/example/platform/checkout/payments/gateway/retry/internal'
const longFile = `${longDir}/IdempotentPaymentRequestRetryPolicyConfigurationPropertiesAutoConfigurationTest.java`
export const longWorktree = join(layoutDir, 'big-repository-PLAT-12345-make-the-checkout-service-retry-idempotent-payment-requests')
export const longName = 'Customer Platform and Payments: services, libraries and infrastructure'

const ME = 'Maximiliane Featherstonehaugh-Wolfeschlegelstein <maximiliane.featherstonehaugh-wolfeschlegelstein@engineering.example.com>'

/** git as nobody in particular: not the user's settings (a global ignore file, hooks, signing) */
export const gitEnv = { ...process.env, GIT_CONFIG_GLOBAL: join(layoutDir, 'gitconfig'), GIT_CONFIG_NOSYSTEM: '1' }
const git = (cwd: string, ...args: string[]) =>
  execFileSync('git', args, { cwd, env: gitEnv, stdio: ['ignore', 'pipe', 'pipe'] }).toString()
const write = (root: string, path: string, text: string) => {
  mkdirSync(dirname(join(root, path)), { recursive: true })
  writeFileSync(join(root, path), text)
}

export function makeRepos() {
  const stamp = join(layoutDir, 'version')
  if (existsSync(stamp) && readFileSync(stamp, 'utf8') === version) return
  // only ever a folder this script made, or a new one
  if (existsSync(layoutDir) && !existsSync(join(layoutDir, 'gitconfig'))) throw new Error(`${layoutDir} exists and is not from this script`)
  rmSync(layoutDir, { recursive: true, force: true })
  mkdirSync(layoutDir, { recursive: true })
  writeFileSync(join(layoutDir, 'gitconfig'), '[user]\n\tname = Ada Example\n\temail = ada@example.com\n[init]\n\tdefaultBranch = main\n')
  console.log(`making the repositories in ${layoutDir}…`)
  makeBig()
  makeConflicted()
  for (let i = 0; i < 60; i++) {
    const d = join(
      many,
      i === 7 ? 'checkout-service-payment-gateway-integration-tests-and-fixtures' : `service-${String(i).padStart(2, '0')}`,
    )
    mkdirSync(d, { recursive: true })
    git(d, 'init', '-q')
    git(d, 'commit', '-q', '--allow-empty', '-m', 'Start')
  }
  writeFileSync(stamp, version)
}

/** The history through `git fast-import`: thousands of refs and commits in a second. */
function makeBig() {
  mkdirSync(big, { recursive: true })
  git(big, 'init', '-q')
  const out: string[] = []
  let mark = 0
  let time = 1_750_000_000
  const data = (s: string) => `data ${Buffer.byteLength(s)}\n${s}\n`
  const commit = (ref: string, message: string, parents: number[], files: [string, string][], who = 'Ada Example <ada@example.com>') => {
    time += 600
    out.push(`commit ${ref}\nmark :${++mark}\nauthor ${who} ${time} +0000\ncommitter ${who} ${time} +0000\n${data(message)}`)
    if (parents.length) out.push(`from :${parents[0]}\n`)
    for (const p of parents.slice(1)) out.push(`merge :${p}\n`)
    for (const [path, text] of files) out.push(`M 100644 inline ${path}\n${data(text)}`)
    return mark
  }
  const ref = (name: string, at: number) => out.push(`reset ${name}\nfrom :${at}\n\n`)

  const tracked: [string, string][] = Array.from({ length: 150 }, (_, i) => [
    `src/module-${i % 12}/file-${i}.ts`,
    `export const n = ${i}\n`,
  ])
  let main = commit('refs/heads/main', 'Start', [], [...tracked, [longFile, 'class A {}\n'], ['min.js', `var a="${'x'.repeat(6000)}"\n`]])
  const mains = [main]
  for (let i = 1; i < 600; i++) mains.push((main = commit('refs/heads/main', `Change number ${i}`, [main], [['log.txt', `${i}\n`]])))
  // a merge of 16 branches at once
  const sides = Array.from({ length: 15 }, (_, i) => commit(`refs/heads/side/${i}`, `Side ${i}`, [mains[500]], [[`side-${i}.txt`, 'x\n']]))
  main = commit('refs/heads/main', 'Merge 15 topic branches', [main, ...sides], [])

  // the current branch: ordinary commits, a commit with 400 files, one with a long message and author
  let tip = main
  for (let i = 0; i < 60; i++) tip = commit(`refs/heads/${longBranch}`, `Step ${i} of the retry work`, [tip], [['retry.txt', `${i}\n`]])
  const files = Array.from({ length: 400 }, (_, i): [string, string] => [
    `${longDir}/part-${i % 20}/Generated${i}.java`,
    `class G${i} {}\n`,
  ])
  tip = commit(`refs/heads/${longBranch}`, 'Generate the client', [tip], files)
  const body = `${longSubject}\n\n${'The gateway answers late rather than never. '.repeat(40)}\n\nhttps://gateway.example.com/${'a1b2c3d4e5'.repeat(20)}\n${Array.from({ length: 60 }, (_, i) => `- point ${i}`).join('\n')}`
  tip = commit(`refs/heads/${longBranch}`, body, [tip], [[longFile, 'class A { int retries; }\n']], ME)
  ref(`refs/remotes/origin/${longBranch}`, tip - 5)
  ref('refs/remotes/origin/main', main)

  // clean and ahead of main, with subjects of every length, for Finish Worktree
  let fin = main
  for (let i = 0; i < 60; i++)
    fin = commit('refs/heads/finish-me', i % 7 ? `Finish step ${i}` : `${i}: ${longSubject}`, [fin], [['finish.txt', `${i}\n`]])

  // 40 branches and 30 tags on the newest commit of main, the rest spread over its history
  for (let i = 0; i < 300; i++) {
    ref(`refs/heads/team-${i % 9}/topic-${i}`, i < 40 ? main : mains[i])
    ref(`refs/remotes/origin/team-${i % 9}/topic-${i}`, i < 40 ? main : mains[i])
    ref(`refs/tags/v${Math.floor(i / 10)}.${i % 10}.0`, i < 30 ? main : mains[i])
  }
  ref(`refs/tags/${longTag}`, main)
  ref(`refs/heads/${otherBranch}`, mains[400])
  execFileSync('git', ['fast-import', '--quiet'], { cwd: big, env: gitEnv, input: out.join('') })

  for (let i = 0; i < 12; i++)
    git(big, 'remote', 'add', i ? `team-${i}-fork` : 'origin', `/nonexistent/${i === 3 ? longBranch : 'group'}/repository-${i}.git`)
  git(big, 'symbolic-ref', 'refs/remotes/origin/HEAD', 'refs/remotes/origin/main')
  git(big, 'checkout', '-q', '-f', longBranch)
  git(big, 'branch', '-q', '--set-upstream-to', `origin/${longBranch}`)
  git(big, 'worktree', 'add', '-q', finishable, 'finish-me')
  git(big, 'worktree', 'add', '-q', longWorktree, otherBranch)
  for (let i = 100; i < 125; i++) git(big, 'worktree', 'add', '-q', `${big}-topic-${i}`, `team-${i % 9}/topic-${i}`)
  for (let i = 0; i < 40; i++) {
    write(big, 'retry.txt', `stash ${i}\n`)
    git(big, 'stash', 'push', '-q', '-m', i === 38 ? longSubject : i === 37 ? longBranch : `Work in progress ${i}`)
  }
  // the checkout: 100 staged files, 100 changed, 100 new ones in long folders
  for (let i = 0; i < 100; i++) write(big, `src/module-${i % 12}/file-${i}.ts`, `export const n = ${i} + 1\n`)
  write(big, longFile, 'class A { int staged; }\n')
  git(big, 'add', '-A')
  for (let i = 50; i < 150; i++) write(big, `src/module-${i % 12}/file-${i}.ts`, `export const n = ${i} + 2\n`)
  write(big, 'min.js', `var b="${'y'.repeat(6000)}"\n`)
  for (let i = 0; i < 100; i++)
    write(big, `${longDir}/untracked-${i % 10}/AnotherRatherLongFileNameForAnUntrackedFile${i}.java`, 'class U {}\n')
}

function makeConflicted() {
  mkdirSync(conflicted, { recursive: true })
  git(conflicted, 'init', '-q')
  const all = (text: string) => {
    for (let i = 0; i < 30; i++)
      write(
        conflicted,
        i ? `src/conflict-${i}.txt` : longFile,
        Array.from({ length: 80 }, (_, l) => (l % 10 ? `line ${l}` : `${text} ${l} ${'word '.repeat(60)}`)).join('\n') + '\n',
      )
    git(conflicted, 'add', '-A')
    git(conflicted, 'commit', '-q', '-m', text)
  }
  all('start')
  git(conflicted, 'checkout', '-q', '-b', longBranch)
  all('theirs')
  git(conflicted, 'checkout', '-q', 'main')
  all('ours')
  try {
    git(conflicted, 'merge', '-q', longBranch)
  } catch {
    return // stopped on the conflicts, as wanted
  }
  throw new Error('the merge was meant to stop on conflicts')
}
