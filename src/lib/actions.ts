import { open } from '@tauri-apps/plugin-dialog'
import { listen } from '@tauri-apps/api/event'
import { api, type BranchScope, type BulkProgress, type BulkResult, type PullGroup, type BlameCommit, type BranchInfo, type Commit, type CompareMode, type FinishMethod, type FinishPlan, type FinishResult, type RebaseStep, type Remote, type ResetMode, type SequencerAction, type Worktree, type WorktreeMode } from './api'
import {
  app, op, dialog, confirm, promptText, repo, toast, openWorktree, forgetRepoPath, saveConfig, addRepoPaths, workspace, openCompare, logConsole, refreshAll, visibleWorktrees, stateOp, openInEditor, logFilter, copyName, listedRepo, type MenuItem, type Field,
} from './store.svelte'
import { plural, samePath, joinPath, parentDir, splitRemote, short, repoName, splitPath } from './ui'

export async function fetchAll() {
  await op('Fetch', (r) => api.fetch(r), { success: 'Fetched all remotes' })
}

export async function pull() {
  const rebase = app.config.settings.pullRebase
  await op(rebase ? 'Pull (rebase)' : 'Pull (merge)', (r) => api.pull(r, rebase), { success: 'Pulled' })
}

export async function pullDialog() {
  const r = await dialog({
    title: 'Update / Pull',
    fields: [
      {
        key: 'mode',
        label: 'Strategy',
        type: 'select',
        value: app.config.settings.pullRebase ? 'rebase' : 'merge',
        options: [
          { value: 'merge', label: 'Merge incoming changes' },
          { value: 'rebase', label: 'Rebase onto incoming changes' },
        ],
      },
    ],
    ok: 'Pull',
  })
  if (!r) return
  await op('Pull', (x) => api.pull(x, r.mode === 'rebase'), { success: 'Pulled' })
}

/**
 * Pull from a branch's context menu: the current branch pulls normally, another local branch is
 * fast-forwarded from its upstream without checkout, a remote branch is pulled into the current one.
 */
export async function pullBranch(b: BranchInfo) {
  const rebase = app.config.settings.pullRebase
  const how = rebase ? 'rebase' : 'merge'
  if (b.kind === 'remote') {
    const cur = app.status?.branch ?? 'HEAD'
    return op(`Pull ${b.name} into ${cur} (${how})`, (r) => api.pullBranch(r, b.name, 'remote', rebase), { success: `Pulled ${b.name} into ${cur}` })
  }
  if (b.current) return pull()
  // git won't update a branch that's checked out elsewhere — pull in that worktree instead
  const wt = otherWorktree(b)
  if (wt) return op(`Pull ${b.name} in ${repoName(wt)} (${how})`, () => api.pull(wt, rebase), { success: `Pulled ${b.name}`, affects: [wt] })
  await op(`Update ${b.name}`, (r) => api.pullBranch(r, b.name, 'local', rebase), { success: `Updated ${b.name} from ${b.upstream}` })
}

// ───────── workspace: Fetch All / Pull All ─────────
// The run itself happens in the backend (fetch_repos / pull_repos: Rust threads, 4 repos at a time,
// each under its repo lock); this side only shows progress from `bulk-progress` events and the results.
// app.busy is left alone, so the rest of the app stays usable meanwhile.

let bulkRun = 0

async function runBulk(title: string, paths: string[], call: (run: number) => Promise<BulkResult[]>) {
  if (app.bulk) {
    toast('info', `${app.bulk.title} is still running`)
    return null
  }
  const run = ++bulkRun
  app.bulk = { title, done: 0, total: paths.length, pending: [...paths] }
  for (const p of paths) delete app.bulkNotes[p]
  const unlisten = await listen<BulkProgress>('bulk-progress', ({ payload: e }) => {
    if (e.run !== run || !app.bulk) return
    app.bulk.done = e.done
    app.bulk.pending = app.bulk.pending.filter((p) => p !== e.path)
  })
  try {
    const res = await call(run)
    report(title, res)
    return res
  } catch (e) {
    logConsole(title, String(e), false, '')
    toast('error', `${title} failed:\n${e}`)
    return null
  } finally {
    unlisten()
    app.bulk = null
    await refreshAll()
  }
}

const outcomeLabel: Record<BulkResult['outcome'], string> = {
  fetched: 'fetched',
  updated: 'updated',
  'up-to-date': 'up to date',
  skipped: 'skipped',
  error: 'failed',
}

/** One Console entry per repository that did something worth reading, flags on skipped/failed rows, one toast. */
function report(title: string, res: BulkResult[]) {
  const n = (o: BulkResult['outcome']) => res.filter((r) => r.outcome === o).length
  for (const r of res) {
    if (r.outcome === 'error' || r.outcome === 'skipped') app.bulkNotes[r.path] = r
    if (r.outcome === 'up-to-date' || (r.outcome === 'fetched' && !r.message)) continue
    logConsole(`${title}: ${repoName(r.path)} ${outcomeLabel[r.outcome]}`, r.message, r.outcome !== 'error', r.path)
  }
  const quiet = res.filter((r) => r.outcome === 'up-to-date' || (r.outcome === 'fetched' && !r.message))
  if (quiet.length) logConsole(`${title}: ${quiet.length} ${quiet[0].outcome === 'fetched' ? 'fetched, no changes' : 'up to date'}`, quiet.map((r) => `${repoName(r.path)}  ${r.message}`.trim()).join('\n'), true, '')
  const parts = (['updated', 'fetched', 'up-to-date', 'skipped', 'error'] as const).filter((o) => n(o)).map((o) => `${n(o)} ${outcomeLabel[o]}`)
  const failed = n('error')
  const hint = failed || n('skipped') ? ' (details in the Console)' : ''
  toast(failed ? 'error' : 'success', `${title}: ${parts.join(' · ') || 'nothing to do'}${hint}`)
}

/** Fetch All: every repository of the workspace (once per repo; its worktrees share the refs). */
export async function fetchWorkspace() {
  const ws = workspace()
  if (!ws.repos.length) return
  await runBulk('Fetch All', ws.repos, (run) => api.fetchRepos(run, ws.repos))
}

/**
 * Pull All: fetch each repository once, then fast-forward it and each linked worktree the sidebar
 * shows (each has its own branch). Skipped: detached, no upstream, merge/rebase in progress, diverged.
 */
export async function pullWorkspace() {
  const ws = workspace()
  if (!ws.repos.length) return
  const groups: PullGroup[] = ws.repos.map((r) => ({ repo: r, worktrees: visibleWorktrees(r).map((w) => w.path) }))
  await runBulk('Pull All', groups.flatMap((g) => [g.repo, ...g.worktrees]), (run) => api.pullRepos(run, groups))
}

/** Fetch one repository or worktree (Overview row). */
export async function fetchOne(path: string) {
  await runBulk(`Fetch ${repoName(path)}`, [path], (run) => api.fetchRepos(run, [path]))
}

/** Fast-forward one repository or worktree when safe, like Pull All (Overview row). */
export async function pullOne(path: string) {
  await runBulk(`Pull ${repoName(path)}`, [path], (run) => api.pullRepos(run, [{ repo: path, worktrees: [] }]))
}

/** IDEA-style push dialog: shows outgoing commits before pushing. */
export async function pushDialog(branch: string | null = null, presetForce = false) {
  const r = repo()
  if (!r) return
  const st = app.status
  const br = branch ?? st?.branch
  if (!br) return toast('error', 'HEAD is detached — create a branch before pushing.')
  const info = app.branches.find((b) => b.kind === 'local' && b.name === br)
  let detail = ''
  let message = ''
  if (info?.upstream && !info.gone) {
    try {
      const shown = 200
      const commits: Commit[] = await api.log(r, { branch: `${info.upstream}..${br}`, skip: 0, limit: shown + 1 })
      if (!commits.length) message = `Nothing to push — ${br} is up to date with ${info.upstream}.`
      else {
        const count = commits.length > shown ? `${shown}+ commits` : plural(commits.length, 'commit')
        message = `${count}: ${br} → ${info.upstream}`
        detail = commits.slice(0, shown).map((c) => `${short(c.hash)}  ${c.subject}`).join('\n')
        if (commits.length > shown) detail += '\n…'
      }
      if (info.behind) message += `\n⚠ The remote has ${plural(info.behind, 'commit')} you don't have. Pull first, or force push.`
    } catch (e) {
      message = String(e)
    }
  } else {
    const remotes = await loadRemotes('This repository has no remote to push to. Add one?')
    if (!remotes) return
    message = `New branch: ${br} will be published to ${remotes.def}/${br} and set as upstream.`
  }
  const res = await dialog({
    title: `Push ${br}`,
    message,
    detail: detail || undefined,
    fields: [
      { key: 'force', label: 'Force push (--force-with-lease)', type: 'checkbox', value: presetForce },
      { key: 'tags', label: 'Push annotated tags (--follow-tags)', type: 'checkbox', value: false },
    ],
    ok: 'Push',
  })
  if (!res) return
  if (res.force && !(await confirm('Force Push', `Force push ${br}? Remote commits not in your branch will be lost (protected by --force-with-lease).`, 'Force Push', true))) return
  await op(`Push ${br}`, (x) => api.push(x, branch, !!res.force, !!res.tags), { success: `Pushed ${br}` })
}

/** The other worktree a local branch is checked out in, if any. */
export function otherWorktree(b: { kind: string; worktree?: string | null }) {
  const r = repo()
  return b.kind === 'local' && b.worktree && r && !samePath(b.worktree, r) ? b.worktree : null
}

export async function checkout(b: { name: string; kind: BranchInfo['kind'] | 'commit'; worktree?: string | null; remote?: string | null }) {
  const kind = b.kind
  if (kind === 'stash') return // refs/stash isn't listed as a branch
  if (b.kind === 'remote') {
    const local = app.branches.find((x) => x.kind === 'local' && x.name === splitRemote(b).branch)
    if (local && otherWorktree(local)) return checkout(local)
  }
  const wt = otherWorktree(b)
  if (wt) {
    if (await confirm('Branch is checked out in another worktree', `"${b.name}" is already checked out in\n${wt}\n\nGit allows a branch in only one worktree at a time. Switch to that worktree instead?`, 'Open Worktree'))
      await openWorktree(wt)
    return
  }
  await op(`Checkout ${b.name}`, (r) => api.checkout(r, b.name, kind), { success: `Checked out ${b.name}` })
}

export async function newBranch(start = '', startLabel = '') {
  const r = await dialog({
    title: startLabel ? `New Branch from ${startLabel}` : 'New Branch',
    fields: [
      { key: 'name', label: 'Branch name', type: 'text', placeholder: 'feature/…' },
      { key: 'checkout', label: 'Checkout branch', type: 'checkbox', value: true },
    ],
    ok: 'Create',
  })
  const name = r?.name?.trim()
  if (!name) return
  await op(`New branch ${name}`, (x) => api.createBranch(x, name, start, !!r!.checkout), { success: `Created ${name}` })
}

export async function checkoutRevision() {
  const rev = await promptText('Checkout Tag or Revision', 'Tag, hash or ref', '', 'Checkout')
  if (rev) await op(`Checkout ${rev}`, (r) => api.checkout(r, rev, 'commit'))
}

export async function deleteBranch(b: BranchInfo) {
  const kind = b.kind === 'remote' ? 'remote' : 'local'
  const what = b.kind === 'remote' ? 'remote branch' : 'branch'
  if (!(await confirm(`Delete ${what}`, `Delete ${what} "${b.name}"?${b.kind === 'remote' ? '\nThis deletes it on the server.' : ''}`, 'Delete', true))) return
  await deleteBranchNamed(b.name, kind)
}

/** Delete a branch (`-d`); when it isn't fully merged, offer to force it. True when it was deleted. */
async function deleteBranchNamed(name: string, kind: BranchScope) {
  let notMerged = false
  const res = await op(`Delete ${name}`, (r) => api.deleteBranch(r, name, kind, false), {
    handled: (_, code) => (notMerged = code === 'branch-not-merged'),
  })
  if (res !== undefined) return true
  if (!notMerged || !(await confirm('Branch not fully merged', `"${name}" is not fully merged. Delete anyway? Its unmerged commits will only be reachable via reflog.`, 'Force Delete', true)))
    return false
  return (await op(`Force delete ${name}`, (r) => api.deleteBranch(r, name, kind, true))) !== undefined
}

export async function renameBranch(b: BranchInfo) {
  const n = await promptText('Rename Branch', 'New name', b.name, 'Rename')
  if (n && n !== b.name) await op(`Rename ${b.name}`, (r) => api.renameBranch(r, b.name, n))
}

export async function mergeInto(rev: string) {
  const cur = app.status?.branch ?? 'HEAD'
  if (!(await confirm('Merge', `Merge ${rev} into ${cur}?`, 'Merge'))) return
  await op(`Merge ${rev}`, (r) => api.merge(r, rev), { success: `Merged ${rev}` })
}

export async function rebaseOnto(rev: string) {
  const cur = app.status?.branch ?? 'HEAD'
  if (!(await confirm('Rebase', `Rebase ${cur} onto ${rev}?`, 'Rebase'))) return
  await op(`Rebase onto ${rev}`, (r) => api.rebase(r, rev), { success: `Rebased onto ${rev}` })
}

export async function newTag(rev: string, label: string) {
  const { list: remotes, def } = (await loadRemotes())!
  const fields: Field[] = [
    { key: 'name', label: 'Tag name', type: 'text', placeholder: 'v1.0.0' },
    { key: 'message', label: 'Message (optional — makes an annotated tag)', type: 'text' },
  ]
  if (remotes.length === 1) fields.push({ key: 'push', label: `Push the tag to ${def} after creating`, type: 'checkbox', value: false })
  else if (remotes.length > 1)
    fields.push({
      key: 'push',
      label: 'Push after creating',
      type: 'select',
      value: '',
      options: [{ value: '', label: "Don't push" }, ...remotes.map((x) => ({ value: x, label: `Push to ${x}` }))],
    })
  const r = await dialog({ title: `New Tag on ${label}`, fields, ok: 'Create Tag' })
  const name = r?.name?.trim()
  if (!name) return
  const ok = await op(`Tag ${name}`, (x) => api.createTag(x, name, rev, r!.message ?? ''))
  const remote = remotes.length === 1 ? (r!.push ? def : '') : String(r!.push ?? '')
  if (ok !== undefined && remote) await op(`Push tag ${name} to ${remote}`, (x) => api.pushTag(x, remote, name), { success: `Pushed ${name} to ${remote}` })
}

// ───────── tags ─────────

/** a tag: its name and the commit it points to */
type TagRef = Pick<BranchInfo, 'name' | 'hash'>

/**
 * The repository's remotes and the one to preselect (origin, else the first). With `none`, having
 * no remote instead asks that question (offering to add one) and returns null.
 */
async function loadRemotes(none?: string) {
  const list = await api.remoteNames(repo() ?? '').catch(() => [] as string[])
  if (!list.length && none) {
    if (await confirm('No Remote', none, 'Add Remote…')) await addRemote()
    return null
  }
  return { list, def: list.includes('origin') ? 'origin' : list[0] }
}

/** Ask for a remote (origin preselected); offers to add one when there is none. null = cancelled. */
async function pickRemote(title: string, message: string, ok: string, danger = false) {
  const remotes = await loadRemotes('This repository has no remote. Add one?')
  if (!remotes) return null
  const res = await dialog({
    title,
    message,
    fields: [{ key: 'remote', label: 'Remote', type: 'select', value: remotes.def, options: remotes.list.map((x) => ({ value: x, label: x })) }],
    ok,
    danger,
  })
  return res ? String(res.remote) : null
}

export async function checkoutTag(t: TagRef) {
  const msg = `Check out tag "${t.name}" (${short(t.hash)})?\n\nHEAD will be detached: commits you make there belong to no branch. To work on top of the tag, create a branch from it instead.`
  if (!(await confirm('Checkout Tag', msg, 'Checkout'))) return
  await op(`Checkout ${t.name}`, (r) => api.checkout(r, `refs/tags/${t.name}`, 'tag'), { success: `HEAD detached at ${t.name}` })
}

export async function pushTag(t: TagRef) {
  const remote = await pickRemote(`Push Tag ${t.name}`, `Push tag "${t.name}" (${short(t.hash)}) to the remote.`, 'Push')
  if (remote) await op(`Push tag ${t.name} to ${remote}`, (r) => api.pushTag(r, remote, t.name), { success: `Pushed ${t.name} to ${remote}` })
}

async function deleteTag(t: TagRef) {
  const msg = `Delete tag "${t.name}" in this repository?\n\nIf it was pushed, it stays on the remote (use Delete on Remote for that).`
  if (!(await confirm('Delete Tag', msg, 'Delete', true))) return
  await op(`Delete tag ${t.name}`, (r) => api.deleteTag(r, t.name), { success: `Deleted tag ${t.name}` })
}

export async function deleteRemoteTag(t: TagRef) {
  const msg = `Delete tag "${t.name}" on the remote? The local tag stays. Anyone who already fetched it keeps their copy.`
  const remote = await pickRemote(`Delete Tag ${t.name} on Remote`, msg, 'Delete on Remote', true)
  if (remote) await op(`Delete tag ${t.name} on ${remote}`, (r) => api.deleteRemoteTag(r, remote, t.name), { success: `Deleted ${t.name} on ${remote}` })
}

/** Switch to the Log and select a commit; if it isn't loaded, the Log filters on `ref` (default: the commit itself). */
export function showInLog(hash: string, ref = hash) {
  app.logFilter = logFilter()
  app.logReveal = { hash, ref }
  app.view = 'log'
}

/** Switch to the Log filtered on a file's history (all branches). */
export function showHistory(path: string) {
  app.logFilter = logFilter(path)
  app.view = 'log'
}

// ───────── annotate ─────────

/** Open the Annotate tab for a file: in the working tree (rev null) or at a revision. */
export function annotate(path: string, rev: string | null = null, line?: number) {
  app.annotateBack = []
  app.annotate = { path, rev, line }
  app.view = 'annotate'
}

/** Annotate the file as it was before `c` (its parent), keeping the current one for Back. */
export function annotatePrevious(c: BlameCommit, line?: number) {
  if (!c.previous) return toast('info', c.uncommitted ? 'The file is not committed yet' : `The file was added in ${short(c.hash)}: there is no earlier revision`)
  if (app.annotate) app.annotateBack.push({ ...app.annotate })
  app.annotate = { path: c.previousPath || c.path, rev: c.previous, line }
}

export function annotateBack() {
  const prev = app.annotateBack.pop()
  if (prev) app.annotate = prev
}

// ───────── compare ─────────

/** The current branch, or HEAD's commit when detached. */
const currentRev = () => app.status?.branch ?? app.status?.head ?? 'HEAD'

/** Compare the current branch (A) with a branch, tag or commit (B): what B has that the current branch doesn't. */
export function compareWithCurrent(rev: string, mode: CompareMode = 'merge-base') {
  const r = repo()
  if (r) openCompare(r, currentRev(), rev, mode)
}

/** Compare a revision (A) with the files in the working tree, uncommitted changes included. */
export function compareWithWorkingTree(rev: string) {
  const r = repo()
  if (r) openCompare(r, rev, null, 'direct')
}

/** Compare two commits selected in the Log, older one as A. */
export function compareTwoCommits(older: string, newer: string) {
  const r = repo()
  if (r) openCompare(r, older, newer, 'direct')
}

/**
 * Compare… : the current branch against its base branch (as Review Changes uses: see repo_details),
 * else its upstream; either side can be changed in the tab.
 */
/** The branch work in `path` is compared with and merged into (see repo_details), or null. */
const baseBranch = async (path: string) => (await api.repoDetails([path]))[0]?.base ?? null

export async function compareBranches() {
  const r = repo()
  if (!r) return
  const base = await baseBranch(r).catch(() => null)
  if (repo() !== r) return
  const has = (n: string) => app.branches.some((b) => b.kind !== 'tag' && b.name === n)
  const upstream = app.status?.upstream
  const a = base && base !== app.status?.branch ? base : upstream && has(upstream) ? upstream : currentRev()
  openCompare(r, a, currentRev())
}

// ───────── review a worktree ─────────

/**
 * Review Changes: the Compare tab for a worktree (or any checkout) with A = its base branch (the
 * remote's default branch, else main/master: see repo_details) and B = its working tree, since the
 * merge base: its commits plus uncommitted and untracked changes. A can be changed in the tab;
 * files can be marked as viewed.
 */
export async function reviewWorktree(path: string) {
  let base: string | null
  try {
    base = await baseBranch(path)
  } catch (e) {
    return toast('error', String(e))
  }
  if (!base) toast('info', 'No base branch found (no origin/HEAD, main or master): showing the uncommitted changes. Pick A to compare with another branch.', 7000)
  app.worktreesOpen = false
  await openCompare(path, base ?? 'HEAD', null, 'merge-base')
}

// ───────── finish a worktree ─────────

const methodLabel: Record<FinishMethod, string> = { merge: 'Merge', squash: 'Squash', rebase: 'Rebase then fast-forward' }
const methodDone: Record<FinishMethod, string> = { merge: 'Merged', squash: 'Squashed', rebase: 'Rebased and fast-forwarded' }

/** Squash message offered: the only subject, or the oldest as the title with every subject listed. */
function squashMessage(branch: string, subjects: string[]) {
  if (subjects.length <= 1) return subjects[0] ?? branch
  return `${subjects[0]}\n\n${subjects.map((x) => `* ${x}`).join('\n')}`
}

/** Where the target is updated, for the dialogs. */
function finishWhere(p: FinishPlan) {
  const t = p.target
  if (p.targetCheckout) return `${t} is checked out in ${repoName(p.targetCheckout)}: it is updated there.`
  const main = `the main worktree (now on ${p.mainBranch ?? 'a detached HEAD'})`
  return (
    `${t} is not checked out anywhere. Rebase, and a Merge that can fast-forward, move it directly without touching a checkout; ` +
    (p.mainProblem
      ? `a merge commit or Squash would need to check it out in the main worktree, which is not possible now: ${p.mainProblem}.`
      : `a merge commit or Squash checks it out in ${main} first.`)
  )
}

/** Show why a worktree can't be finished; with uncommitted changes, offer to open it to commit. */
async function finishRefused(path: string, p: FinishPlan, reasons: string[]) {
  const message = `${repoName(path)} can't be finished now:\n\n${reasons.map((r) => `• ${r}`).join('\n')}`
  if (p.dirty && p.problems.length === 1) {
    if (await confirm('Finish Worktree', message, 'Open Worktree to Commit')) {
      await openWorktree(path)
      app.view = 'commit'
    }
  } else await dialog({ title: 'Finish Worktree', message, ok: 'OK', cancel: null })
}

/**
 * Finish Worktree: land a linked worktree's branch on a target branch (default: the local base
 * branch) by merge, squash or rebase + fast-forward, then remove the worktree, delete the branch
 * and push the target as chosen. Everything is checked first (see finish_plan); a conflict stops
 * with the checkout left in its merge / rebase state for the banner, keeping worktree and branch.
 */
export async function finishWorktree(path: string) {
  let plan: FinishPlan
  try {
    plan = await api.finishPlan(path, null)
  } catch (e) {
    return toast('error', String(e))
  }
  if (plan.problems.length) return finishRefused(path, plan, plan.problems)
  const branch = plan.branch!
  const targets = plan.branches.filter((b) => b !== branch)
  if (!targets.length) return finishRefused(path, plan, [`There is no other local branch to merge ${branch} into.`])
  const warn = plan.targetProblems.length ? `\n\n⚠ ${plan.targetProblems.join('\n⚠ ')}` : ''
  const res = await dialog({
    title: `Finish Worktree ${repoName(path)}`,
    message:
      `Land ${branch} (${plural(plan.ahead, 'commit')} not on ${plan.target ?? 'the target'}) on the target branch:\n` +
      `• Merge: git merge ${branch} where the target is checked out.\n` +
      `• Squash: one new commit on the target with all of ${branch}'s changes; you edit its message next. ` +
      `${branch}'s own commits are not in the target then, so deleting ${branch} needs -D (force).\n` +
      `• Rebase then fast-forward: rebase ${branch} onto the target in this worktree, then move the target to it.\n\n` +
      (plan.target ? finishWhere(plan) + '\n' : '') +
      `On a conflict it stops there for you to resolve (banner); the worktree and branch are kept.${warn}`,
    detail: plan.subjects.length ? plan.subjects.join('\n') : undefined,
    fields: [
      { key: 'target', label: 'Target branch', type: 'select', value: plan.target && targets.includes(plan.target) ? plan.target : targets[0], options: targets.map((b) => ({ value: b, label: b === plan.base ? `${b} (base branch)` : b })) },
      {
        key: 'method',
        label: 'Method',
        type: 'select',
        value: 'merge',
        options: (['merge', 'squash', 'rebase'] as FinishMethod[]).map((m) => ({ value: m, label: methodLabel[m] })),
      },
      { key: 'noFf', label: 'Merge: always create a merge commit (--no-ff)', type: 'checkbox', value: true },
      { key: 'remove', label: 'Then remove the worktree (git worktree remove)', type: 'checkbox', value: true },
      { key: 'deleteBranch', label: `Then delete branch ${branch} (-d; -D after Squash)`, type: 'checkbox', value: true },
      { key: 'push', label: 'Then push the target branch', type: 'checkbox', value: false },
    ],
    ok: 'Continue…',
  })
  if (!res) return
  const target = String(res.target)
  const method = res.method as FinishMethod
  const noFf = !!res.noFf
  let deleteBranch = !!res.deleteBranch
  if (target !== plan.target) {
    try {
      plan = await api.finishPlan(path, target)
    } catch (e) {
      return toast('error', String(e))
    }
  }
  const reasons = [...plan.problems, ...plan.targetProblems]
  if (reasons.length) return finishRefused(path, plan, reasons)
  if (res.remove && plan.locked) return toast('error', `${repoName(path)} is locked: unlock it first, or untick "remove the worktree".`)
  if (deleteBranch && !res.remove) {
    deleteBranch = false
    toast('info', `${branch} is kept: it can't be deleted while the worktree has it checked out.`)
  }
  // decided by the backend (finish_plan), which does what it says
  const checkoutMain = method === 'merge' ? (noFf ? plan.mainCheckout.mergeNoFf : plan.mainCheckout.merge) : plan.mainCheckout[method]
  if (checkoutMain && plan.mainProblem) return finishRefused(path, plan, [`${target} is not checked out anywhere, and the main worktree can't check it out: ${plan.mainProblem}.`])
  let message = ''
  if (method === 'squash' && plan.ahead > 0) {
    const m = await dialog({
      title: `Squash ${branch} into ${target}`,
      message:
        `One new commit on ${target} with the changes of ${plural(plan.ahead, 'commit')}. ${finishWhere(plan)}` +
        (deleteBranch ? `\n${branch} is then deleted with -D: its own commits are not part of ${target}.` : ''),
      fields: [{ key: 'message', label: 'Commit message', type: 'textarea', value: squashMessage(branch, plan.subjects) }],
      ok: 'Squash and Finish',
    })
    if (!m) return
    message = String(m.message ?? '')
    if (!message.trim()) return toast('error', 'The commit message is empty.')
  } else if (checkoutMain && target !== plan.base) {
    if (!(await confirm('Finish Worktree', `${target} is not checked out anywhere: it will be checked out in the main worktree (now on ${plan.mainBranch ?? 'a detached HEAD'}) for the merge commit.`, 'Continue'))) return
  }

  // run the branch and worktree commands from the target's checkout (or the main worktree), never from the worktree itself
  const home = plan.targetCheckout ?? plan.main
  const cur = repo()
  if (res.remove && home && cur && samePath(cur, path)) await openWorktree(home)
  const name = repoName(path)
  let result: FinishResult | undefined
  await op(`Finish ${name}: ${methodLabel[method]} ${branch} into ${target}`, async () => {
    result = await api.finishWorktree(path, target, method, noFf, message)
    return result.log
  }, { affects: [path] }) // started from the sidebar, the active repository may be another one
  if (!result) return
  if (result.stopped) {
    const where = result.stopped
    if (!samePath(repo() ?? '', where)) await openWorktree(where)
    app.view = 'commit'
    const again = method === 'rebase' ? `fast-forward ${target} and finish` : 'finish'
    await dialog({
      title: 'Finish Worktree stopped',
      message:
        `The ${method === 'rebase' ? 'rebase' : method === 'squash' ? 'squash merge' : 'merge'} stopped in ${repoName(where)} ` +
        `(conflicts${method === 'squash' ? ', or the commit failed' : ''}: details in the Console). ` +
        `Resolve them with the banner (Resolve Conflicts…, then Continue), or Abort.\n\n` +
        `The worktree and ${branch} are kept. Afterwards, run Finish Worktree again to ${again}.`,
      ok: 'OK',
      cancel: null,
    })
    return
  }
  const at = result.checkout ?? plan.main
  const affects = [at ?? path]
  const done = [plan.ahead ? `${methodDone[method]} ${branch} into ${target}` : `${target} already had ${branch}`]
  if (res.remove && at) {
    const ok = await removeWorktreeAt(at, path, affects)
    if (ok === undefined) {
      deleteBranch = false
      done.push(`the worktree and ${branch} were kept`)
    } else {
      forgetRepoPath(path, at)
      done.push('removed the worktree')
    }
  }
  if (deleteBranch && at) {
    const ok = await op(`Delete branch ${branch}`, () => api.finishDeleteBranch(at, branch, target, method === 'squash' && plan.ahead > 0), { affects })
    if (ok !== undefined) done.push(`deleted ${branch}`)
  }
  if (res.push) {
    const ok = await op(`Push ${target}`, () => api.push(at ?? path, target, false, false), { affects })
    if (ok !== undefined) done.push(`pushed ${target}`)
  }
  toast('success', done.join(', '))
}

/** Context-menu items for a tag (Branches popup, Log branch tree). */
export function tagMenuItems(t: TagRef, extra: (MenuItem | '-')[] = []): (MenuItem | '-')[] {
  const cur = app.status?.branch
  const items: (MenuItem | '-')[] = [
    { label: 'Checkout…', action: () => checkoutTag(t) },
    { label: `New Branch from '${t.name}'…`, action: () => newBranch(t.name, t.name) },
  ]
  if (cur) items.push({ label: `Merge '${t.name}' into '${cur}'`, action: () => mergeInto(t.name) })
  items.push(
    '-',
    { label: 'Show in Log', action: () => showInLog(t.hash, t.name) },
    { label: 'Compare with Current', action: () => compareWithCurrent(t.name) },
    { label: 'Copy Name', action: () => copyName(t.name) },
    { label: 'Push Tag…', action: () => pushTag(t) },
    ...extra,
    '-',
    { label: 'Delete…', danger: true, action: () => deleteTag(t) },
    { label: 'Delete on Remote…', danger: true, action: () => deleteRemoteTag(t) },
  )
  return items
}

/** Copy Name / Copy Branch Name / Copy Path for a checkout; Copy Branch Name is disabled without a branch (detached, unknown). */
export function copyItems(path: string, branch?: string | null): MenuItem[] {
  return [
    { label: 'Copy Name', action: () => copyName(repoName(path)) },
    { label: 'Copy Branch Name', disabled: !branch, action: () => copyName(branch!) },
    { label: 'Copy Path', action: () => copyName(path) },
  ]
}

/**
 * Context-menu items for a worktree or checkout at `path` (Worktrees panel, sidebar, Overview):
 * `open`, Open in Editor, Copy Name / Branch Name / Path, then `extra`, Review Changes, Finish Worktree… and `tail`.
 * `branch` is the checked-out branch, for Copy Branch Name.
 * The `no…` flags disable an item; `beforeFinish` runs before Finish Worktree.
 */
export function worktreeMenuItems(
  path: string,
  o: { open: MenuItem; branch?: string | null; noEditor?: boolean; noReview?: boolean; noFinish?: boolean; beforeFinish?: () => void; extra?: (MenuItem | '-')[]; tail?: (MenuItem | '-')[] },
): (MenuItem | '-')[] {
  return [
    o.open,
    { label: 'Open in Editor', disabled: o.noEditor, action: () => openInEditor([path]) },
    ...copyItems(path, o.branch),
    '-',
    ...(o.extra ?? []),
    { label: 'Review Changes', disabled: o.noReview, action: () => reviewWorktree(path) },
    { label: 'Finish Worktree…', disabled: o.noFinish, action: () => { o.beforeFinish?.(); finishWorktree(path) } },
    ...(o.tail ?? []),
  ]
}

export async function resetTo(hash: string) {
  const cur = app.status?.branch ?? 'HEAD'
  const r = await dialog({
    title: `Reset ${cur} to ${short(hash)}`,
    fields: [
      {
        key: 'mode',
        label: 'Mode',
        type: 'select',
        value: 'mixed',
        options: [
          { value: 'soft', label: 'Soft — keep changes staged' },
          { value: 'mixed', label: 'Mixed — keep changes in working tree (unstaged)' },
          { value: 'keep', label: 'Keep — reset, but abort if local changes would be lost' },
          { value: 'hard', label: 'Hard — discard all changes (destructive)' },
        ],
      },
    ],
    ok: 'Reset',
    danger: true,
  })
  if (r) await op(`Reset (${r.mode})`, (x) => api.reset(x, hash, r.mode as ResetMode))
}

/**
 * Which of `hashes` are already on the current branch's upstream (rewriting them needs a force push).
 * null when there is no upstream or it can't be read.
 */
async function pushedOf(r: string, hashes: string[]) {
  const upstream = app.status?.upstream
  if (!upstream) return null
  const unpushed = await api.log(r, { branch: `${upstream}..HEAD`, skip: 0, limit: 0 }).catch(() => null)
  if (!unpushed) return null
  const set = new Set(unpushed.map((c) => c.hash))
  return { upstream, pushed: hashes.filter((h) => !set.has(h)) }
}

/** Edit the message of a commit on the current branch (HEAD is amended, older ones rebased). */
export async function rewordCommit(c: Commit) {
  const r = repo()
  if (!r) return
  let message: string
  try {
    message = (await api.commitDetail(r, c.hash)).message
  } catch (e) {
    return toast('error', String(e))
  }
  const isHead = app.status?.head === c.hash
  const p = await pushedOf(r, [c.hash])
  const warning = p?.pushed.length ? `⚠ This commit is already pushed to ${p.upstream}. After editing you'll need to force push.` : ''
  const res = await dialog({
    title: `Edit Commit Message (${short(c.hash)})`,
    message: [isHead ? '' : 'The commits after it are rewritten (new hashes).', warning].filter(Boolean).join('\n') || undefined,
    fields: [{ key: 'message', label: 'Commit message', type: 'textarea', value: message }],
    ok: 'Save',
  })
  if (!res) return
  const msg = String(res.message ?? '')
  if (!msg.trim()) return toast('error', 'The commit message is empty.')
  if (msg.trim() === message.trim()) return
  await op(`Edit message of ${short(c.hash)}`, (x) => api.reword(x, c.hash, msg), { success: 'Commit message updated' })
}

/**
 * Squash commits of the current branch into one. `commits` newest first (Log order);
 * they don't have to be adjacent (later ones are moved up to the oldest, like IntelliJ).
 */
export async function squashCommits(commits: Commit[]) {
  const r = repo()
  if (!r || commits.length < 2) return
  if (commits.some((c) => c.parents.length > 1)) return toast('error', "Merge commits can't be squashed.")
  const oldestFirst = [...commits].reverse()
  let messages: string[]
  try {
    messages = await Promise.all(oldestFirst.map((c) => api.commitDetail(r, c.hash).then((d) => d.message)))
  } catch (e) {
    return toast('error', String(e))
  }
  const p = await pushedOf(r, commits.map((c) => c.hash))
  const warning = p?.pushed.length ? `\n⚠ Some of these commits are already pushed to ${p.upstream}. After squashing you'll need to force push.` : ''
  const res = await dialog({
    title: `Squash ${commits.length} Commits`,
    message: `The commits are combined into one at the position of the oldest. Commits in between are replayed after it.${warning}`,
    detail: oldestFirst.map((c) => `${short(c.hash)}  ${c.subject}`).join('\n'),
    fields: [{ key: 'message', label: 'Commit message', type: 'textarea', value: messages.join('\n\n') }],
    ok: 'Squash',
  })
  if (!res) return
  const message = String(res.message ?? '')
  if (!message.trim()) return toast('error', 'The commit message is empty.')
  await op(`Squash ${commits.length} commits`, (x) => api.squash(x, commits.map((c) => c.hash), message), {
    success: `Squashed ${commits.length} commits`,
  })
}

/** Open the Interactive Rebase dialog for the commits from `c` (inclusive) to HEAD. */
export async function interactiveRebaseFrom(c: Commit) {
  const r = repo()
  if (!r) return
  if (app.status?.state.kind) return toast('error', 'Finish or abort the current merge / rebase / cherry-pick first.')
  let commits
  try {
    commits = await api.rebasePlan(r, c.hash)
  } catch (e) {
    return toast('error', String(e))
  }
  const p = await pushedOf(r, commits.map((x) => x.hash))
  app.rebase = { repo: r, from: c.hash, commits, upstream: p?.upstream ?? null, pushed: p?.pushed ?? [] }
}

/**
 * Run the interactive rebase planned in the dialog. Returns false when nothing happened
 * (the dialog stays open to fix the plan); true when it ran, stopped at an `edit` line or a conflict.
 */
export async function runInteractiveRebase(from: string, steps: RebaseStep[]) {
  const n = steps.length
  let failed = false
  const res = await op(`Interactive rebase of ${plural(n, 'commit')}`, (x) => api.interactiveRebase(x, from, steps), {
    handled: () => ((failed = true), false),
  })
  const stopped = app.status?.state.kind === 'rebasing'
  if (res !== undefined) {
    if (stopped) toast('info', 'The rebase stopped at a commit marked edit. Change it (Commit panel, Amend), then click Continue in the banner.', 9000)
    else toast('success', 'Rebase finished')
  }
  return !failed || stopped
}

/**
 * Commit with `message` what is staged (`staged` files). With nothing staged it offers to stage the
 * `unstaged` paths first; an empty message during a merge concludes the merge. Then the push dialog
 * if `andPush`. True when it committed.
 */
export async function commitChanges(
  message: string,
  o: { amend: boolean; signoff: boolean; andPush: boolean; conflicts: number; staged: number; unstaged: string[] },
): Promise<boolean> {
  const st = app.status
  if (!st) return false
  if (o.conflicts) return (toast('error', 'Resolve all conflicts before committing.'), false)
  const merging = st.state.kind === 'merging'
  if (!o.staged && !o.amend) {
    if (!o.unstaged.length && !st.state.kind) return (toast('info', 'Nothing to commit.'), false)
    if (o.unstaged.length) {
      if (!(await confirm('Nothing Staged', `No changes are staged. Stage all ${plural(o.unstaged.length, 'changed file')} and commit?`, 'Stage All & Commit'))) return false
      if ((await op('Stage all', (r) => api.stage(r, o.unstaged))) === undefined) return false
    }
  }
  if (!message.trim() && !o.amend && !merging) return (toast('error', 'Please enter a commit message.'), false)
  const res = await op(o.amend ? 'Amend commit' : 'Commit', (r) =>
    !message.trim() && merging ? api.sequencer(r, 'merge', 'continue') : api.commit(r, message, o.amend, o.signoff),
  )
  if (res === undefined) return false
  toast('success', o.amend ? 'Commit amended' : 'Committed')
  if (o.andPush) await pushDialog(null, o.amend)
  return true
}

/** Undo the last commit (HEAD): soft reset, so its changes are staged again. */
export async function undoCommit(c: Commit) {
  const st = app.status
  // HEAD is on its upstream when nothing is ahead of it
  if (st?.upstream && !st.ahead && !(await confirm('Undo Commit', `${short(c.hash)} is already pushed to ${st.upstream}. Undo it anyway? Pushing afterwards needs a force push.`, 'Undo Commit', true)))
    return
  await op(`Undo commit ${short(c.hash)}`, (x) => api.undoCommit(x, c.hash), { success: 'Commit undone; its changes are staged' })
}

/** Fold the staged changes into commit `c` (HEAD is amended, an older commit rewritten with the ones after it). */
export async function fixupCommit(c: Commit) {
  const r = repo()
  if (!r) return
  const staged = (app.status?.files ?? []).filter((f) => !f.conflict && !f.untracked && f.index !== ' ')
  if (!staged.length) return toast('info', 'Stage the changes to fold into the commit first.')
  const isHead = app.status?.head === c.hash
  const p = await pushedOf(r, [c.hash])
  const ok = await confirm(
    `Fixup ${short(c.hash)}`,
    [
      `Fold the staged changes (${plural(staged.length, 'file')}) into “${c.subject}”? Its message is kept.`,
      isHead ? '' : 'The commits after it are rewritten (new hashes). Unstaged changes are kept.',
      p?.pushed.length ? `⚠ This commit is already pushed to ${p.upstream}. Afterwards you'll need to force push.` : '',
    ].filter(Boolean).join('\n'),
    'Fixup',
    false,
    staged.map((f) => f.path).join('\n'),
  )
  if (ok) await op(`Fixup ${short(c.hash)}`, (x) => api.fixupCommit(x, c.hash), { success: 'Staged changes folded into the commit' })
}

/** Run `f` on the current repository; an error becomes a toast. */
async function withRepo(f: (r: string) => Promise<unknown>) {
  const r = repo()
  if (r) await f(r).catch((e) => toast('error', String(e)))
}

/** Open the commit's page on the remote (GitHub, GitLab, Bitbucket…) in the browser. */
export const openCommitOnRemote = (c: Commit) => withRepo((r) => api.openCommitOnRemote(r, c.hash))
export const copyCommitMessage = (c: Commit) => withRepo(async (r) => copyName((await api.commitDetail(r, c.hash)).message, 'the commit message'))
/** the commit as a patch that `git am` can apply */
export const copyCommitPatch = (c: Commit) => withRepo(async (r) => copyName(await api.commitPatch(r, c.hash), 'the commit as a patch'))

export const cherryPick = (c: Commit) => op(`Cherry-pick ${short(c.hash)}`, (r) => api.cherryPick(r, c.hash))
export const revertCommit = (c: Commit) => op(`Revert ${short(c.hash)}`, (r) => api.revert(r, c.hash))

/** Resolve a conflicted file with one side's version (or its deletion). True when it worked. */
export async function acceptSide(path: string, side: 'ours' | 'theirs') {
  return (await op(`Accept ${side} for ${path}`, (r) => api.acceptSide(r, path, side))) !== undefined
}

export async function sequencer(action: SequencerAction) {
  const kind = app.status?.state.kind
  const opName = kind && stateOp[kind]
  if (!opName) return
  if (action === 'abort' && !(await confirm(`Abort ${opName}`, `Abort the ${opName} and return to the state before it started?`, 'Abort', true))) return
  await op(`${opName} --${action}`, (r) => api.sequencer(r, opName, action))
}

export async function stashChanges() {
  const r = await dialog({
    title: 'Stash Changes',
    fields: [
      { key: 'message', label: 'Message', type: 'text' },
      { key: 'untracked', label: 'Include untracked files', type: 'checkbox', value: true },
    ],
    ok: 'Stash',
  })
  if (r) await op('Stash', (x) => api.stashPush(x, r.message ?? '', !!r.untracked), { success: 'Changes stashed' })
}

/** Context-menu items for a local or remote branch, shared by the Log branch tree and Branches popup (tags: tagMenuItems). */
export function branchMenuItems(b: BranchInfo, extra: (MenuItem | '-')[] = []): (MenuItem | '-')[] {
  const cur = app.status?.branch
  const isCur = b.kind === 'local' && b.current
  const items: (MenuItem | '-')[] = []
  if (!isCur) items.push({ label: 'Checkout', action: () => checkout(b) })
  items.push({ label: `New Branch from '${b.name}'…`, action: () => newBranch(b.name, b.name) })
  if (!isCur && cur) {
    items.push(
      '-',
      { label: `Merge '${b.name}' into '${cur}'`, action: () => mergeInto(b.name) },
      { label: `Rebase '${cur}' onto '${b.name}'`, action: () => rebaseOnto(b.name) },
    )
  }
  const wt = otherWorktree(b)
  if (wt) items.unshift({ label: `Open Worktree '${repoName(wt)}'`, action: () => openWorktree(wt) }, '-')
  if (!isCur && !wt) items.push({ label: 'Checkout in New Worktree…', action: () => newWorktree(b) })
  if (b.kind === 'remote' && cur) {
    items.push('-', { label: `Pull '${b.name}' into '${cur}'`, action: () => pullBranch(b) })
  }
  if (b.kind === 'local') {
    items.push('-')
    if (b.upstream && !b.gone)
      items.push({ label: isCur || otherWorktree(b) ? 'Pull' : 'Pull (fast-forward only)', action: () => pullBranch(b) })
    items.push({ label: 'Push…', action: () => pushDialog(b.name) }, { label: 'Rename…', action: () => renameBranch(b) })
  }
  items.push('-')
  if (!isCur) items.push({ label: 'Compare with Current', action: () => compareWithCurrent(b.name) })
  items.push({ label: 'Copy Name', action: () => copyName(b.name) }, ...extra)
  if (!isCur && !wt) items.push('-', { label: 'Delete', danger: true, action: () => deleteBranch(b) })
  // checked out in a linked worktree (this one or another): git can't delete it without removing that first
  else if (b.kind === 'local' && b.worktree && !samePath(b.worktree, listedRepo(repo()) ?? ''))
    items.push('-', { label: 'Delete Branch and Worktree…', danger: true, action: () => removeWorktreeOf(b) })
  return items
}

// ───────── ignore ─────────

const preview = (ps: string[]) => (ps.length <= 3 ? ps.join('  ') : `${ps.slice(0, 3).join('  ')}  … (${ps.length})`)

/**
 * Ignore unversioned files: pick this file / its folder / its extension, and .gitignore or
 * .git/info/exclude. `files` are repo-relative; with `dirs` (a folder row) only the folder is offered.
 */
export async function addToGitignore(files: string[], dirs: string[] = []) {
  if (!repo()) return
  const folders = dirs.length ? dirs : [...new Set(files.map((f) => splitPath(f).dir).filter(Boolean))]
  let choices: { value: string; label: string; patterns: string[] }[]
  try {
    const none = Promise.resolve([] as string[])
    const [f, d, e] = await Promise.all([
      dirs.length ? none : api.ignorePatterns(files, 'file'),
      api.ignorePatterns(folders, 'dir'),
      dirs.length ? none : api.ignorePatterns(files, 'ext'),
    ])
    choices = [
      { value: 'file', label: `${f.length === 1 ? 'This file' : `These ${f.length} files`}:  ${preview(f)}`, patterns: f },
      { value: 'dir', label: `${d.length === 1 ? 'This folder' : `These ${d.length} folders`}:  ${preview(d)}`, patterns: d },
      { value: 'ext', label: `All files with ${e.length === 1 ? 'this extension' : 'these extensions'}:  ${preview(e)}`, patterns: e },
    ].filter((c) => c.patterns.length)
  } catch (err) {
    return toast('error', String(err))
  }
  if (!choices.length) return
  const res = await dialog({
    title: 'Add to .gitignore',
    message: 'Patterns starting with / match from the repository root only.',
    fields: [
      { key: 'what', label: 'Ignore', type: 'select', value: choices[0].value, options: choices.map(({ value, label }) => ({ value, label })) },
      {
        key: 'where',
        label: 'Write to',
        type: 'select',
        value: 'shared',
        options: [
          { value: 'shared', label: '.gitignore in the repository root (commit it to share)' },
          { value: 'local', label: '.git/info/exclude (only in this clone, not committed)' },
        ],
      },
    ],
    ok: 'Add',
  })
  const c = res && choices.find((x) => x.value === res.what)
  if (!c) return
  const local = res!.where === 'local'
  const out = await op(local ? 'Add to .git/info/exclude' : 'Add to .gitignore', (x) => api.addToIgnore(x, c.patterns, local))
  if (out) toast('success', out)
}

// ───────── worktrees ─────────

const slug = (s: string) => s.replace(/[^\w.-]+/g, '-').replace(/^-+|-+$/g, '')

async function mainWorktree(r: string) {
  const list = await api.worktreeList(r).catch(() => [] as Worktree[])
  return list.find((w) => w.main)?.path ?? r
}

/**
 * New worktree dialog. With `from` (a branch or tag) the matching mode is preselected;
 * a commit hash can be passed as `{ name: hash, kind: 'commit' }`.
 */
export async function newWorktree(from?: { name: string; kind: string; remote?: string | null }) {
  const r = repo()
  if (!r) return
  const main = await mainWorktree(r)
  const base = repoName(main)
  const kind = from?.kind
  const mode: WorktreeMode = !from ? 'new' : kind === 'local' ? 'existing' : kind === 'remote' ? 'remote' : 'detached'
  const local = kind === 'remote' ? splitRemote(from!).branch : (from?.name ?? '')
  const branchExists = (n: string) => app.branches.some((b) => b.kind === 'local' && b.name === n)
  const res = await dialog({
    title: from ? `New Worktree from ${kind === 'commit' ? short(from.name) : from.name}` : 'New Worktree',
    message: 'Creates a second working directory for this repository, so you can work on another branch without stashing or switching.',
    fields: [
      {
        key: 'mode',
        label: 'Branch',
        type: 'select',
        value: mode === 'remote' && branchExists(local) ? 'existing' : mode,
        options: [
          { value: 'new', label: 'Create a new branch' },
          { value: 'existing', label: 'Check out an existing local branch' },
          { value: 'remote', label: 'Track a remote branch (creates local branch)' },
          { value: 'detached', label: 'Detached HEAD at a revision' },
        ],
      },
      { key: 'branch', label: 'Branch name (new / existing / local tracking branch)', type: 'text', value: mode === 'detached' ? '' : local, placeholder: 'feature/…' },
      { key: 'start', label: 'Start point (for new / remote / detached; empty = HEAD)', type: 'text', value: mode === 'existing' ? '' : (from?.name ?? '') },
      { key: 'path', label: 'Folder (empty = next to the main worktree, named after the branch)', type: 'text', placeholder: joinPath(parentDir(main), `${base}-…`) },
      { key: 'open', label: 'Open the new worktree in Stashwick', type: 'checkbox', value: true },
    ],
    ok: 'Create Worktree',
  })
  if (!res) return
  const m = res.mode as WorktreeMode
  const branch = String(res.branch ?? '').trim()
  const start = String(res.start ?? '').trim()
  if (m !== 'detached' && !branch) return toast('error', 'Enter a branch name.')
  if (m === 'remote' && !start) return toast('error', 'Enter the remote branch (e.g. origin/feature) as start point.')
  const tail = slug(m === 'detached' ? (start ? short(start) : 'detached') : branch) || 'worktree'
  const path = String(res.path ?? '').trim() || joinPath(parentDir(main), `${base}-${tail}`)
  const out = await op(`Add worktree ${repoName(path)}`, (x) => api.worktreeAdd(x, path, m, branch, start), { success: `Worktree created: ${path}` })
  if (out !== undefined && res.open) await openWorktree(path)
}

/** git worktree remove, run in `main`; offers a force remove when it has local changes. undefined: not removed. */
async function removeWorktreeAt(main: string, path: string, affects?: string[]) {
  const name = repoName(path)
  let dirty = false
  const ok = await op(`Remove worktree ${name}`, () => api.worktreeAction(main, 'remove', path), {
    handled: (_, code) => (dirty = code === 'worktree-dirty'),
    affects,
  })
  if (!dirty || !(await confirm('Worktree has local changes', `"${name}" has modified or untracked files. Remove it anyway? Those changes will be lost.`, 'Force Remove', true))) return ok
  return op(`Force remove worktree ${name}`, () => api.worktreeAction(main, 'force-remove', path), { affects })
}

/** Remove a linked worktree and, if ticked in the dialog (it is by default), the branch it has checked out. */
export async function removeWorktree(w: Worktree) {
  const r = repo()
  if (!r || w.main) return
  const label = repoName(w.path)
  if (w.locked !== null) return toast('error', `Worktree "${label}" is locked${w.locked ? ` (${w.locked})` : ''}. Unlock it first.`)
  const branch = w.branch
  const res = await dialog({
    title: 'Remove Worktree',
    message: `Delete the worktree folder\n${w.path}${branch ? '\n\nIf the branch is not merged, you are asked before it is deleted.' : ''}`,
    fields: branch ? [{ key: 'branch', label: `Also delete branch "${branch}"`, type: 'checkbox', value: true }] : [],
    ok: 'Remove',
    danger: true,
  })
  if (!res) return
  // run from the main worktree (and step out of it first), so removing the worktree you are in also works
  const main = await mainWorktree(r)
  if (samePath(r, w.path)) await openWorktree(main)
  if ((await removeWorktreeAt(main, w.path)) === undefined) return
  forgetRepoPath(w.path, main)
  if (branch && res.branch) {
    if (await deleteBranchNamed(branch, 'local')) toast('success', `Removed worktree ${label} and branch ${branch}`)
  } else toast('success', `Removed worktree ${label}`)
}

/** Branch menu: remove the linked worktree that has `b` checked out, and the branch with it. */
async function removeWorktreeOf(b: BranchInfo) {
  const r = repo()
  if (!r || !b.worktree) return
  const w = (await api.worktreeList(r).catch(() => [] as Worktree[])).find((x) => samePath(x.path, b.worktree!))
  if (!w || w.main) return toast('error', `"${b.name}" is not checked out in a linked worktree any more.`)
  await removeWorktree(w)
}

export async function lockWorktree(w: Worktree) {
  if (w.locked !== null) return op(`Unlock worktree ${repoName(w.path)}`, (r) => api.worktreeAction(r, 'unlock', w.path))
  const reason = await promptText('Lock Worktree', 'Reason (optional) — a locked worktree is never pruned or removed', '', 'Lock')
  if (reason !== null) await op(`Lock worktree ${repoName(w.path)}`, (r) => api.worktreeAction(r, 'lock', w.path, reason))
}

export async function moveWorktree(w: Worktree) {
  const to = await promptText('Move Worktree', 'New folder', w.path, 'Move')
  if (!to || samePath(to, w.path)) return
  const r = repo()!
  const main = await mainWorktree(r)
  const wasActive = samePath(r, w.path)
  if (wasActive) await openWorktree(main)
  const ok = await op(`Move worktree ${repoName(w.path)}`, () => api.worktreeAction(main, 'move', w.path, to))
  if (ok === undefined) return
  const dest = await api.openRepo(to).catch(() => to)
  for (const ws of app.config.workspaces) ws.repos = ws.repos.map((p) => (samePath(p, w.path) ? dest : p))
  if (wasActive) await openWorktree(dest)
  else saveConfig()
}

export async function pruneWorktrees() {
  await op('Prune worktrees', (r) => api.worktreeAction(r, 'prune', ''), { success: 'Pruned stale worktree entries' })
}

// ───────── remotes ─────────

export async function addRemote() {
  const r = repo()
  if (!r) return
  const existing = await api.remoteNames(r).catch(() => [] as string[])
  const res = await dialog({
    title: 'Add Remote',
    fields: [
      { key: 'name', label: 'Name', type: 'text', value: existing.length ? '' : 'origin', placeholder: 'upstream' },
      { key: 'url', label: 'URL', type: 'text', placeholder: 'https://github.com/org/project.git' },
      { key: 'fetch', label: 'Fetch after adding', type: 'checkbox', value: true },
    ],
    ok: 'Add',
  })
  if (!res) return
  const name = String(res.name ?? '').trim()
  const url = String(res.url ?? '').trim()
  if (!name || !url) return toast('error', 'Enter a name and a URL for the remote.')
  const ok = await op(`Add remote ${name}`, (x) => api.remoteAdd(x, name, url), { success: res.fetch ? undefined : `Added remote ${name}` })
  if (ok !== undefined && res.fetch) await fetchAll()
}

export async function renameRemote(rm: Remote) {
  const n = await promptText(`Rename Remote ${rm.name}`, 'New name (remote-tracking branches and upstreams follow)', rm.name, 'Rename')
  if (n && n !== rm.name) await op(`Rename remote ${rm.name}`, (x) => api.remoteRename(x, rm.name, n), { success: `Renamed ${rm.name} to ${n}` })
}

export async function removeRemote(rm: Remote) {
  const msg = `Remove remote "${rm.name}"?\n\nIts remote-tracking branches are deleted and branches tracking it lose their upstream. Nothing on the server is changed.`
  if (!(await confirm('Remove Remote', msg, 'Remove', true))) return
  await op(`Remove remote ${rm.name}`, (x) => api.remoteRemove(x, rm.name), { success: `Removed remote ${rm.name}` })
}

/** Change the fetch and push URL of a remote; only the fields that were edited are written. */
export async function editRemoteUrls(rm: Remote) {
  const url0 = rm.urls[0] ?? ''
  const push0 = rm.pushUrls[0] ?? ''
  const extra = [
    rm.urls.length > 1 ? `It has ${rm.urls.length} fetch URLs; this changes the first.` : '',
    rm.pushUrls.length > 1 ? `It has ${rm.pushUrls.length} push URLs; a new push URL replaces all of them.` : '',
  ].filter(Boolean).join('\n')
  const res = await dialog({
    title: `Change URL of ${rm.name}`,
    message: extra || undefined,
    fields: [
      { key: 'url', label: 'URL', type: 'text', value: url0 },
      { key: 'push', label: 'Push URL (empty = same as URL)', type: 'text', value: push0 },
    ],
    ok: 'Save',
  })
  if (!res) return
  const url = String(res.url ?? '').trim()
  const push = String(res.push ?? '').trim()
  if (!url) return toast('error', 'The URL is empty.')
  if (url === url0 && push === push0) return
  await op(`Change URL of ${rm.name}`, async (x) => {
    const out: string[] = []
    if (url !== url0) out.push(await api.remoteSetUrl(x, rm.name, url, false))
    if (push !== push0) out.push(await api.remoteSetUrl(x, rm.name, push, true))
    return out.filter(Boolean).join('\n')
  }, { success: `Updated ${rm.name}` })
}

// ───────── clone / init ─────────

/** Clone a repository into a folder, add it to the workspace and select it. */
export async function cloneRepository() {
  // default parent: the last one used, else the folder next to the active (or first) repo
  const near = repo() ?? workspace().repos[0]
  const res = await dialog({
    title: 'Clone Repository',
    message: 'HTTPS uses your credential helper and SSH your agent; Stashwick never asks for a password.',
    fields: [
      { key: 'url', label: 'Repository URL or path', type: 'text', placeholder: 'https://github.com/org/project.git' },
      { key: 'parent', label: 'Clone into folder', type: 'folder', value: app.config.cloneParent || (near ? parentDir(near) : '') },
      { key: 'name', label: 'Folder name (empty = from the URL)', type: 'text', placeholder: 'project' },
    ],
    ok: 'Clone',
  })
  if (!res) return
  const url = String(res.url ?? '').trim()
  const parent = String(res.parent ?? '').trim()
  if (!url) return toast('error', 'Enter the URL or path of the repository to clone.')
  if (!parent) return toast('error', 'Choose the folder to clone into.')
  let name = String(res.name ?? '').trim()
  if (!name) name = await api.cloneDirName(url)
  const path = joinPath(parent, name)
  app.config.cloneParent = parent
  saveConfig()
  const out = await op(`Clone ${name}`, () => api.cloneRepo(parent, url, name), { global: true, success: `Cloned into ${path}` })
  if (out === undefined) return
  await addRepoPaths([path], true)
  await openWorktree(path)
}

/** Run `git init` in a folder (or just add it if it already is a repository) and select it. */
export async function initRepository() {
  const dir = await open({ directory: true, title: 'Choose a folder for the new Git repository' })
  if (!dir || Array.isArray(dir)) return
  const title = `Init ${repoName(dir)}`
  let inside = ''
  let out = await op(title, () => api.initRepo(dir, false), { global: true, handled: (e, code) => !!(inside = code === 'inside-repository' ? e : '') })
  if (inside) {
    if (!(await confirm('Folder is inside a repository', `${inside}.\n\nCreate a separate repository in this folder anyway?`, 'Create Repository'))) return
    out = await op(title, () => api.initRepo(dir, true), { global: true })
  }
  if (out === undefined) return
  await addRepoPaths([dir])
  await openWorktree(dir)
}
