import { open } from '@tauri-apps/plugin-dialog'
import { listen } from '@tauri-apps/api/event'
import {
  api,
  type BranchScope,
  type CheckoutKind,
  type ErrorCode,
  type BulkProgress,
  type BulkResult,
  type PullGroup,
  type BlameCommit,
  type BranchInfo,
  type Commit,
  type CompareMode,
  type FinishMethod,
  type FinishPlan,
  type FinishResult,
  type RebaseStep,
  type MergeMethod,
  type PickOptions,
  type Remote,
  type ResetMode,
  type SequencerAction,
  type Worktree,
  type WorktreeMode,
} from './api'
import {
  app,
  op,
  newOpId,
  cancelDone,
  dialog,
  confirm,
  promptText,
  repo,
  toast,
  openWorktree,
  forgetRepoPath,
  saveConfig,
  addRepoPaths,
  workspace,
  openCompare,
  logConsole,
  refreshAll,
  visibleWorktrees,
  stateOp,
  openInEditor,
  openInTerminal,
  logFilter,
  copyName,
  listedRepo,
  type MenuItem,
  type Field,
} from './store.svelte'
import { t } from './i18n'
import type { TrackerLink } from './links'
import { reposIn, mapRepos, sectionById } from './sections'
import { splitRemote, short, deletableUpstream } from './ui'
import { samePath, normPath, joinPath, parentDir, resolvePath, repoName, splitPath } from './paths'
import { sourceRoot, jvmReference } from './sourceRoots'

export async function fetchAll() {
  await op(t('actions.opFetch'), (r, cancel) => api.fetch(r, cancel), { success: t('actions.fetchedAll'), cancellable: true })
}

export async function pull() {
  const rebase = app.config.settings.pullRebase
  await op(rebase ? t('actions.opPullRebase') : t('actions.opPullMerge'), (r) => api.pull(r, rebase), { success: t('actions.pulled') })
}

export async function pullDialog() {
  const r = await dialog({
    title: t('actions.pullDialogTitle'),
    fields: [
      {
        key: 'mode',
        label: t('actions.pullStrategy'),
        type: 'select',
        value: app.config.settings.pullRebase ? 'rebase' : 'merge',
        options: [
          { value: 'merge', label: t('actions.pullMergeOption') },
          { value: 'rebase', label: t('actions.pullRebaseOption') },
        ],
      },
    ],
    ok: t('actions.pull'),
  })
  if (!r) return
  await op(t('actions.pull'), (x) => api.pull(x, r.mode === 'rebase'), { success: t('actions.pulled') })
}

/**
 * Pull from a branch's context menu: the current branch pulls normally, another local branch is
 * fast-forwarded from its upstream without checkout, a remote branch is pulled into the current one.
 */
export async function pullBranch(b: BranchInfo) {
  const rebase = app.config.settings.pullRebase
  if (b.kind === 'remote') {
    const p = { branch: b.name, current: app.status?.branch ?? 'HEAD' }
    const title = rebase ? t('actions.opPullIntoRebase', p) : t('actions.opPullIntoMerge', p)
    return op(title, (r) => api.pullBranch(r, b.name, 'remote', rebase), { success: t('actions.pulledInto', p) })
  }
  if (b.current) return pull()
  // git won't update a branch that's checked out elsewhere — pull in that worktree instead
  const wt = otherWorktree(b)
  if (wt) {
    const p = { branch: b.name, worktree: repoName(wt) }
    const title = rebase ? t('actions.opPullInWorktreeRebase', p) : t('actions.opPullInWorktreeMerge', p)
    return op(title, () => api.pull(wt, rebase), { success: t('actions.pulledBranch', { branch: b.name }), affects: [wt] })
  }
  await op(t('actions.opUpdateBranch', { branch: b.name }), (r) => api.pullBranch(r, b.name, 'local', rebase), {
    success: t('actions.updatedFrom', { branch: b.name, upstream: b.upstream ?? '' }),
  })
}

// ───────── workspace: Fetch All / Pull All ─────────
// The run itself happens in the backend (fetch_repos / pull_repos: Rust threads, 4 repos at a time,
// each under its repo lock); this side only shows progress from `bulk-progress` events and the results.
// app.busy is left alone, so the rest of the app stays usable meanwhile. The status bar's Cancel
// stops it by its `run` id (cancelOp): the fetches running stop, the repositories left are skipped.

async function runBulk(title: string, paths: string[], call: (run: number) => Promise<BulkResult[]>) {
  if (app.bulk) {
    toast('info', t('actions.bulkStillRunning', { title: app.bulk.title }))
    return null
  }
  const run = newOpId()
  app.bulk = { run, title, done: 0, total: paths.length, pending: [...paths] }
  for (const p of paths) delete app.bulkNotes[p]
  const unlisten = await listen<BulkProgress>('bulk-progress', ({ payload: e }) => {
    if (e.run !== run || !app.bulk) return
    app.bulk.done = e.done
    app.bulk.pending = app.bulk.pending.filter((p) => p !== e.path)
  })
  try {
    const res = await call(run)
    report(title, res, app.cancelling.includes(run))
    return res
  } catch (e) {
    logConsole(title, String(e), false, '')
    toast('error', t('store.opFailed', { title, error: String(e) }))
    return null
  } finally {
    unlisten()
    cancelDone(run)
    app.bulk = null
    await refreshAll()
  }
}

/** Console title of one repository's result in a Fetch All / Pull All run. */
const outcomeTitle = (o: BulkResult['outcome'], p: { title: string; repo: string }) =>
  t(
    (
      {
        fetched: 'actions.bulkRepoFetched',
        updated: 'actions.bulkRepoUpdated',
        'up-to-date': 'actions.bulkRepoUpToDate',
        skipped: 'actions.bulkRepoSkipped',
        error: 'actions.bulkRepoFailed',
      } as const
    )[o],
    p,
  )

/** How many repositories had an outcome, for the result toast ("2 updated"). */
const outcomeCount = (o: BulkResult['outcome'], count: number) =>
  t(
    (
      {
        fetched: 'actions.bulkCountFetched',
        updated: 'actions.bulkCountUpdated',
        'up-to-date': 'actions.bulkCountUpToDate',
        skipped: 'actions.bulkCountSkipped',
        error: 'actions.bulkCountFailed',
      } as const
    )[o],
    { count },
  )

/**
 * One Console entry per repository that did something worth reading, flags on skipped/failed rows,
 * one toast. `cancelled`: the user stopped the run (the repositories it didn't do are skipped).
 */
function report(title: string, res: BulkResult[], cancelled: boolean) {
  const n = (o: BulkResult['outcome']) => res.filter((r) => r.outcome === o).length
  for (const r of res) {
    if (r.outcome === 'error' || r.outcome === 'skipped') app.bulkNotes[r.path] = r
    if (r.outcome === 'up-to-date' || (r.outcome === 'fetched' && !r.message)) continue
    logConsole(outcomeTitle(r.outcome, { title, repo: repoName(r.path) }), r.message, r.outcome !== 'error', r.path)
  }
  const quiet = res.filter((r) => r.outcome === 'up-to-date' || (r.outcome === 'fetched' && !r.message))
  if (quiet.length) {
    const qp = { title, count: quiet.length }
    const quietTitle = quiet[0].outcome === 'fetched' ? t('actions.bulkQuietFetched', qp) : t('actions.bulkQuietUpToDate', qp)
    logConsole(quietTitle, quiet.map((r) => `${repoName(r.path)}  ${r.message}`.trim()).join('\n'), true, '')
  }
  const parts = (['updated', 'fetched', 'up-to-date', 'skipped', 'error'] as const).filter((o) => n(o)).map((o) => outcomeCount(o, n(o)))
  const failed = n('error')
  const summary = parts.join(' · ')
  if (cancelled) return toast('info', t('actions.bulkCancelled', { title, summary }))
  const text = !summary
    ? t('actions.bulkNothing', { title })
    : failed || n('skipped')
      ? t('actions.bulkSummaryDetails', { title, summary })
      : t('actions.bulkSummary', { title, summary })
  toast(failed ? 'error' : 'success', text)
}

/** What Fetch All / Pull All work on: section `section` of the workspace (`sec`), or all of it when there is no such section. */
function bulkScope(section: string | null) {
  const ws = workspace()
  const sec = sectionById(ws, section)
  return { sec, repos: sec ? reposIn(ws, sec.id) : ws.repos }
}

/** Fetch All: every repository of the workspace or of one section (once per repo; its worktrees share the refs). */
export async function fetchWorkspace(section: string | null = null) {
  const { sec, repos } = bulkScope(section)
  if (!repos.length) return
  const title = sec ? t('actions.fetchSectionTitle', { section: sec.name }) : t('actions.fetchAllTitle')
  await runBulk(title, repos, (run) => api.fetchRepos(run, repos))
}

/**
 * Pull All: fetch each repository (of the workspace or of one section) once, then fast-forward it and
 * each linked worktree the sidebar shows (each has its own branch). Skipped: detached, no upstream,
 * merge/rebase in progress, diverged.
 */
export async function pullWorkspace(section: string | null = null) {
  const { sec, repos } = bulkScope(section)
  if (!repos.length) return
  const title = sec ? t('actions.pullSectionTitle', { section: sec.name }) : t('actions.pullAllTitle')
  const groups: PullGroup[] = repos.map((r) => ({ repo: r, worktrees: visibleWorktrees(r).map((w) => w.path) }))
  await runBulk(
    title,
    groups.flatMap((g) => [g.repo, ...g.worktrees]),
    (run) => api.pullRepos(run, groups),
  )
}

/** Fetch one repository or worktree (Overview row). */
export async function fetchOne(path: string) {
  await runBulk(t('actions.fetchRepo', { repo: repoName(path) }), [path], (run) => api.fetchRepos(run, [path]))
}

/** Fast-forward one repository or worktree when safe, like Pull All (Overview row). */
export async function pullOne(path: string) {
  await runBulk(t('actions.pullRepo', { repo: repoName(path) }), [path], (run) => api.pullRepos(run, [{ repo: path, worktrees: [] }]))
}

/** IDEA-style push dialog: shows outgoing commits before pushing. */
export async function pushDialog(branch: string | null = null, presetForce = false) {
  const r = repo()
  if (!r) return
  const st = app.status
  const br = branch ?? st?.branch
  if (!br) return toast('error', t('actions.pushDetached'))
  const info = app.branches.find((b) => b.kind === 'local' && b.name === br)
  // where it goes: the upstream, else the same name on the default remote (as the backend pushes);
  // a protected branch is never force-pushed (the backend refuses it too)
  let dest = info?.upstream ?? null
  let detail = ''
  let message = ''
  if (info?.upstream && !info.gone) {
    try {
      const shown = 200
      const commits: Commit[] = await api.log(r, { branches: [`${info.upstream}..${br}`], skip: 0, limit: shown + 1 })
      if (!commits.length) message = t('actions.pushNothing', { branch: br, upstream: info.upstream })
      else {
        const p = { branch: br, upstream: info.upstream }
        message =
          commits.length > shown
            ? t('actions.pushOutgoingMore', { ...p, count: shown })
            : t('actions.pushOutgoing', { ...p, count: commits.length })
        detail = commits
          .slice(0, shown)
          .map((c) => `${short(c.hash)}  ${c.subject}`)
          .join('\n')
        if (commits.length > shown) detail += '\n…'
      }
      if (info.behind) message += '\n' + t('actions.pushBehind', { count: info.behind })
    } catch (e) {
      message = String(e)
    }
  } else {
    const remotes = await loadRemotes(t('actions.pushNoRemote'))
    if (!remotes) return
    message = t('actions.pushNewBranch', { branch: br, remote: remotes.def })
    dest ??= `${remotes.def}/${br}`
  }
  const noForce = isProtectedBranch(dest)
  if (noForce) message += '\n' + t('be.protect.forcePush', { branch: dest! })
  const res = await dialog({
    title: t('actions.pushTitle', { branch: br }),
    message,
    detail: detail || undefined,
    fields: [
      ...(noForce ? [] : [{ key: 'force', label: t('actions.pushForce'), type: 'checkbox' as const, value: presetForce }]),
      { key: 'tags', label: t('actions.pushTags'), type: 'checkbox', value: false },
    ],
    ok: t('actions.push'),
  })
  if (!res) return
  if (res.force && !(await confirm(t('actions.forcePush'), t('actions.forcePushConfirm', { branch: br }), t('actions.forcePush'), true)))
    return
  await pushOp(branch, br, !!res.force, !!res.tags)
}

/** The push rejections the push flow explains in a dialog instead of an error toast (pushRejected). */
const PUSH_REJECTED: ErrorCode[] = ['push-diverged', 'push-stale-lease', 'push-remote-rejected']

/** Push `branch` (null = current; `br` its name); `expected`: the lease of a force push (api.push). */
async function pushOp(branch: string | null, br: string, force: boolean, tags: boolean, expected: string | null = null) {
  let rejected = null as { err: string; code: ErrorCode } | null
  await op(t('actions.pushTitle', { branch: br }), (x, cancel) => api.push(x, branch, force, tags, expected, cancel), {
    success: t('actions.pushed', { branch: br }),
    cancellable: true,
    handled: (err, code) => {
      if (!code || !PUSH_REJECTED.includes(code)) return false
      rejected = { err, code }
      return true
    },
  })
  if (rejected) await pushRejected(branch, br, tags, rejected.err, rejected.code)
}

/**
 * A push the remote refused. The server's own refusal is only shown (forcing doesn't help). Else the
 * branch pushed to is fetched and its commits that `br` lacks listed, with Pull (current branch only)
 * and Force Push (not on a protected branch), which is pinned to the fetched tip: a commit pushed
 * after this dialog showed makes it fail (and come back here) rather than be deleted unseen.
 */
async function pushRejected(branch: string | null, br: string, tags: boolean, err: string, code: ErrorCode) {
  const title = t('actions.pushRejectedTitle', { branch: br })
  if (code === 'push-remote-rejected') {
    await dialog({ title, message: t('actions.pushServerRefused'), detail: err, ok: t('common.close'), cancel: null })
    return
  }
  const d = await op(t('actions.opPushDiagnose', { branch: br }), (x, cancel) => api.pushDiagnosis(x, branch, cancel), {
    cancellable: true,
  })
  if (!d) return
  const p = { target: d.target, branch: br, count: d.remoteOnlyCount }
  const rebase = app.config.settings.pullRebase
  const canPull = br === app.status?.branch
  const canForce = !d.protected
  const lines = [
    !d.remoteOnlyCount
      ? t('actions.pushRemoteMoved', p)
      : code === 'push-stale-lease'
        ? t('actions.pushStaleLease', p)
        : t('actions.pushDiverged', p),
    canPull ? t(rebase ? 'actions.pushHintPullRebase' : 'actions.pushHintPullMerge', p) : t('actions.pushHintCheckout', p),
    !canForce
      ? t('be.protect.forcePush', { branch: d.target })
      : !d.remoteOnlyCount
        ? ''
        : d.allMine
          ? t('actions.pushHintForceMine', p)
          : t('actions.pushHintForceTheirs', p),
  ]
  const more = d.remoteOnlyCount - d.remoteOnly.length
  const detail =
    d.remoteOnly.map((c) => `${short(c.hash)}  ${c.author}  ${c.subject}`).join('\n') +
    (more > 0 ? '\n' + t('actions.pushMoreCommits', { count: more }) : '')
  const pullLabel = t(rebase ? 'actions.opPullRebase' : 'actions.opPullMerge')
  const force = { label: t('actions.forcePush'), danger: true }
  const main = canPull ? { label: pullLabel } : canForce ? force : null
  const r = await dialog({
    title,
    message: lines.filter(Boolean).join('\n\n'),
    detail: detail || undefined,
    ok: main?.label ?? t('common.close'),
    danger: main === force,
    cancel: main ? undefined : null,
    alt: canPull && canForce ? force : undefined,
  })
  if (!r || !main) return
  if (r.alt || main === force) return pushOp(branch, br, true, tags, d.remoteTip)
  // the branch pushed to, which may not be the upstream (a new branch whose name was taken)
  const target = app.branches.find((b) => b.kind === 'remote' && b.name === d.target)
  await (target ? pullBranch(target) : pull())
}

/** The current repository's files with staged changes (a conflicted file's index entry isn't one). */
function stagedFiles() {
  return (app.status?.files ?? []).filter((f) => !f.conflict && !f.untracked && f.index !== ' ')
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
    if (
      await confirm(
        t('actions.checkedOutElsewhereTitle'),
        t('actions.checkedOutElsewhere', { branch: b.name, path: wt }),
        t('actions.openWorktree'),
      )
    )
      await openWorktree(wt)
    return
  }
  await checkoutCarrying(b.name, kind, b.name, t('actions.checkedOut', { ref: b.name }))
}

/**
 * git checkout `name`; when git refuses because uncommitted changes would be overwritten, offers to
 * carry them to the new branch (stash, check out, pop: IntelliJ's smart checkout) or to leave them
 * in the stash. `label`: how the user knows the ref; `success`: the toast after a plain checkout.
 */
async function checkoutCarrying(name: string, kind: CheckoutKind, label: string, success?: string) {
  let refused: string | null = null
  await op(t('actions.opCheckout', { ref: label }), (r) => api.checkout(r, name, kind), {
    success,
    handled: (err, code) => code === 'local-changes' && ((refused = err), true),
  })
  if (refused === null) return
  const res = await dialog({
    title: t('actions.carryTitle', { ref: label }),
    message: t('actions.carryMessage', { ref: label }),
    detail: refused,
    ok: t('actions.carryChanges'),
    alt: { label: t('actions.stashAndCheckout') },
  })
  if (!res) return
  const out = await op(t('actions.opCheckout', { ref: label }), (r) => api.checkoutCarry(r, name, kind, !res.alt))
  if (!out) return
  if (out.conflicts) toast('error', t('actions.carryConflicts', { ref: label }))
  else if (out.partial) toast('error', t('actions.carryPartial', { ref: label, error: out.error ?? '' }))
  else if (out.error) toast('error', t('actions.carryNotRestored', { ref: label, error: out.error }))
  else if (out.stashed) toast('success', t('actions.carryStashed', { ref: label }))
  else toast('success', t('actions.carryDone', { ref: label }))
}

export async function newBranch(start = '', startLabel = '') {
  const r = await dialog({
    title: startLabel ? t('actions.newBranchFrom', { start: startLabel }) : t('actions.newBranch'),
    fields: [
      { key: 'name', label: t('actions.branchName'), type: 'text', placeholder: 'feature/…' },
      { key: 'checkout', label: t('actions.checkoutBranch'), type: 'checkbox', value: true },
    ],
    ok: t('common.create'),
  })
  const name = r?.name?.trim()
  if (!name) return
  await op(t('actions.opNewBranch', { branch: name }), (x) => api.createBranch(x, name, start, !!r!.checkout), {
    success: t('actions.created', { branch: name }),
  })
}

export async function checkoutRevision() {
  const rev = await promptText(t('actions.checkoutRevisionTitle'), t('actions.revisionLabel'), '', t('actions.checkout'))
  if (rev) await checkoutCarrying(rev, 'commit', rev)
}

export async function deleteBranch(b: BranchInfo) {
  if (b.kind === 'remote') {
    const msg = t('actions.deleteRemoteBranchConfirm', { branch: b.name })
    if (await confirm(t('actions.deleteRemoteBranchTitle'), msg, t('common.delete'), true)) await deleteBranchNamed(b.name, 'remote')
    return
  }
  const up = deletableUpstream(b.name, app.branches)
  const res = await dialog({
    title: t('actions.deleteBranchTitle'),
    message: t('actions.deleteBranchConfirm', { branch: b.name }),
    fields: up ? [{ key: 'remote', label: t('actions.alsoDeleteRemoteBranch', { branch: up }), type: 'checkbox', value: false }] : [],
    ok: t('common.delete'),
    danger: true,
  })
  if (!res) return
  if ((await deleteBranchNamed(b.name, 'local')) && up && res.remote) await deleteBranchNamed(up, 'remote')
}

/** Whether `name` is a protected remote branch (a remote's main, master or default branch, e.g. origin/main). */
const isProtectedBranch = (name: string | null | undefined) =>
  !!name && app.branches.some((x) => x.kind === 'remote' && x.name === name && x.protected)

/** Delete a branch (`-d`); when it isn't fully merged, offer to force it. True when it was deleted. */
async function deleteBranchNamed(name: string, kind: BranchScope) {
  let notMerged = false
  const res = await op(t('actions.opDelete', { branch: name }), (r) => api.deleteBranch(r, name, kind, false), {
    handled: (_, code) => (notMerged = code === 'branch-not-merged'),
  })
  if (res !== undefined) return true
  if (!notMerged || !(await confirm(t('actions.notMergedTitle'), t('actions.notMerged', { branch: name }), t('actions.forceDelete'), true)))
    return false
  return (await op(t('actions.opForceDelete', { branch: name }), (r) => api.deleteBranch(r, name, kind, true))) !== undefined
}

export async function renameBranch(b: BranchInfo) {
  const n = await promptText(t('actions.renameBranchTitle'), t('actions.newName'), b.name, t('common.rename'))
  if (n && n !== b.name) await op(t('actions.opRename', { branch: b.name }), (r) => api.renameBranch(r, b.name, n))
}

/** Merge `rev` into the current branch: plain (fast-forward when possible), always a merge commit, or squashed. */
export async function mergeInto(rev: string) {
  const r0 = repo()
  if (!r0) return
  if (app.status?.state.kind) return toast('error', t('actions.finishCurrentFirst'))
  const cur = app.status?.branch ?? 'HEAD'
  // its commits not in the current branch, oldest first: the count, and a squash's message
  const incoming = await api.compareCommits(r0, 'HEAD', rev).then(
    (c) => c.onlyB.map((x) => x.subject).reverse(),
    () => null,
  )
  const res = await dialog({
    title: t('actions.merge'),
    message:
      (incoming
        ? t('actions.mergeIntoCount', { rev, current: cur, count: incoming.length })
        : t('actions.mergeConfirm', { rev, current: cur })) +
      '\n\n' +
      t('actions.mergeMethodsHelp'),
    fields: [
      {
        key: 'method',
        label: t('actions.method'),
        type: 'select',
        value: 'merge',
        options: [
          { value: 'merge', label: t('actions.mergeMethodMerge') },
          { value: 'no-ff', label: t('actions.mergeMethodNoFf') },
          { value: 'squash', label: t('actions.mergeMethodSquash') },
        ],
      },
    ],
    ok: t('actions.merge'),
  })
  if (!res) return
  const method = res.method as MergeMethod
  let message = ''
  if (method === 'squash') {
    // the backend refuses too; asked here before the message is written
    if (stagedFiles().length) return toast('error', t('be.branches.squashStaged'))
    const m = await dialog({
      title: t('actions.squashMergeTitle', { rev, current: cur }),
      fields: [{ key: 'message', label: t('actions.commitMessage'), type: 'textarea', value: squashMessage(rev, incoming ?? []) }],
      ok: t('actions.merge'),
    })
    message = String(m?.message ?? '').trim()
    if (!message) return
  }
  await op(t('actions.opMerge', { rev }), (r) => api.merge(r, rev, method, message), { success: t('actions.merged', { rev }) })
}

export async function rebaseOnto(rev: string) {
  const cur = app.status?.branch ?? 'HEAD'
  if (!(await confirm(t('actions.rebase'), t('actions.rebaseConfirm', { rev, current: cur }), t('actions.rebase')))) return
  await op(t('actions.opRebaseOnto', { rev }), (r) => api.rebase(r, rev), { success: t('actions.rebasedOnto', { rev }) })
}

export async function newTag(rev: string, label: string) {
  const { list: remotes, def } = (await loadRemotes())!
  const fields: Field[] = [
    { key: 'name', label: t('actions.tagName'), type: 'text', placeholder: 'v1.0.0' },
    { key: 'message', label: t('actions.tagMessage'), type: 'text' },
  ]
  if (remotes.length === 1) fields.push({ key: 'push', label: t('actions.pushTagTo', { remote: def }), type: 'checkbox', value: false })
  else if (remotes.length > 1)
    fields.push({
      key: 'push',
      label: t('actions.pushAfterCreating'),
      type: 'select',
      value: '',
      options: [
        { value: '', label: t('actions.dontPush') },
        ...remotes.map((x) => ({ value: x, label: t('actions.pushTo', { remote: x }) })),
      ],
    })
  const r = await dialog({ title: t('actions.newTagOn', { target: label }), fields, ok: t('actions.createTag') })
  const name = r?.name?.trim()
  if (!name) return
  const ok = await op(t('actions.opTag', { tag: name }), (x) => api.createTag(x, name, rev, r!.message ?? ''))
  const remote = remotes.length === 1 ? (r!.push ? def : '') : String(r!.push ?? '')
  if (ok !== undefined && remote)
    await op(t('actions.opPushTag', { tag: name, remote }), (x, cancel) => api.pushTag(x, remote, name, cancel), {
      success: t('actions.pushedTo', { tag: name, remote }),
      cancellable: true,
    })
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
    if (await confirm(t('actions.noRemoteTitle'), none, t('actions.addRemoteEllipsis'))) await addRemote()
    return null
  }
  return { list, def: list.includes('origin') ? 'origin' : list[0] }
}

/** Ask for a remote (origin preselected); offers to add one when there is none. null = cancelled. */
async function pickRemote(title: string, message: string, ok: string, danger = false) {
  const remotes = await loadRemotes(t('actions.noRemote'))
  if (!remotes) return null
  const res = await dialog({
    title,
    message,
    fields: [
      {
        key: 'remote',
        label: t('actions.remote'),
        type: 'select',
        value: remotes.def,
        options: remotes.list.map((x) => ({ value: x, label: x })),
      },
    ],
    ok,
    danger,
  })
  return res ? String(res.remote) : null
}

export async function checkoutTag(tag: TagRef) {
  const msg = t('actions.checkoutTagConfirm', { tag: tag.name, hash: short(tag.hash) })
  if (!(await confirm(t('actions.checkoutTagTitle'), msg, t('actions.checkout')))) return
  await checkoutCarrying(`refs/tags/${tag.name}`, 'tag', tag.name, t('actions.detachedAt', { tag: tag.name }))
}

export async function pushTag(tag: TagRef) {
  const remote = await pickRemote(
    t('actions.pushTagTitle', { tag: tag.name }),
    t('actions.pushTagMessage', { tag: tag.name, hash: short(tag.hash) }),
    t('actions.push'),
  )
  if (remote)
    await op(t('actions.opPushTag', { tag: tag.name, remote }), (r, cancel) => api.pushTag(r, remote, tag.name, cancel), {
      success: t('actions.pushedTo', { tag: tag.name, remote }),
      cancellable: true,
    })
}

async function deleteTag(tag: TagRef) {
  const msg = t('actions.deleteTagConfirm', { tag: tag.name })
  if (!(await confirm(t('actions.deleteTagTitle'), msg, t('common.delete'), true))) return
  await op(t('actions.opDeleteTag', { tag: tag.name }), (r) => api.deleteTag(r, tag.name), {
    success: t('actions.deletedTag', { tag: tag.name }),
  })
}

export async function deleteRemoteTag(tag: TagRef) {
  const msg = t('actions.deleteRemoteTagConfirm', { tag: tag.name })
  const remote = await pickRemote(t('actions.deleteRemoteTagTitle', { tag: tag.name }), msg, t('actions.deleteOnRemote'), true)
  if (remote)
    await op(t('actions.opDeleteRemoteTag', { tag: tag.name, remote }), (r) => api.deleteRemoteTag(r, remote, tag.name), {
      success: t('actions.deletedOn', { tag: tag.name, remote }),
    })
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
  if (!c.previous) return toast('info', c.uncommitted ? t('actions.notCommittedYet') : t('actions.addedIn', { hash: short(c.hash) }))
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

/** The branch work in `path` is compared with and merged into (see repo_details), or null. */
const baseBranch = async (path: string) => (await api.repoDetails([path]))[0]?.base ?? null

/**
 * Compare… : the current branch against its base branch (as Review Changes uses: see repo_details),
 * else its upstream; either side can be changed in the tab.
 */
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

// ───────── issue links ─────────

/** `path`'s repository's own tracker references in commit messages, or null (see links.ts). */
export const trackerLink = (path: string | null): TrackerLink | null => (path ? (app.config.issueLinks[baseKey(path)] ?? null) : null)

/** Issue Links…: the pattern of a repository's tracker references and where they link to. */
export async function editIssueLinks(path: string) {
  const cur = trackerLink(path)
  const r = await dialog({
    title: t('actions.issueLinksTitle', { repo: repoName(path) }),
    message: t('actions.issueLinksHelp'),
    fields: [
      { key: 'pattern', label: t('actions.issueLinksPattern'), type: 'text', value: cur?.pattern ?? '', placeholder: '[A-Z]+-\\d+' },
      {
        key: 'url',
        label: t('actions.issueLinksUrl'),
        type: 'text',
        value: cur?.url ?? '',
        placeholder: 'https://acme.atlassian.net/browse/$0',
      },
    ],
    ok: t('common.save'),
  })
  if (!r) return
  const pattern = String(r.pattern ?? '').trim()
  const url = String(r.url ?? '').trim()
  if (pattern) {
    try {
      new RegExp(pattern)
    } catch (e) {
      return toast('error', t('actions.issueLinksBadPattern', { error: String(e) }))
    }
    if (!/^https?:\/\//i.test(url)) return toast('error', t('actions.issueLinksBadUrl'))
  }
  app.config.issueLinks = withRepoEntry(app.config.issueLinks, path, pattern ? { pattern, url } : null)
  saveConfig()
}

// ───────── base branch ─────────

/** The key of `path`'s repository in Config.baseBranches: its main checkout (a worktree shares it),
 *  written one way (normPath: git gives a worktree's main checkout with `/` on Windows too). */
const baseKey = (path: string) => normPath(app.summaries[path]?.main ?? path)

/** `map` (a per-repository config map) with `value` for `path`'s repository, or without its entry when null. */
function withRepoEntry<T>(map: Record<string, T>, path: string, value: T | null): Record<string, T> {
  const all = { ...map }
  if (value) all[baseKey(path)] = value
  else delete all[baseKey(path)]
  return all
}

/** The base branch chosen for `path`'s repository with Use as Base Branch…, or undefined (automatic). */
export const chosenBase = (path: string | null) => (path ? app.config.baseBranches[baseKey(path)] : undefined)

/** Store the chosen base branches (null: automatic again), tell the backend at once, and reload the branches (their marks) and the Log's graph. */
async function setChosenBase(path: string, branch: string | null) {
  const bases = (app.config.baseBranches = withRepoEntry(app.config.baseBranches, path, branch))
  saveConfig()
  try {
    await api.setBaseBranches(bases)
  } catch (e) {
    toast('error', String(e))
  }
  await refreshAll()
}

/**
 * Use as Base Branch…: remote branch `b` becomes the base branch of the current repository for
 * Review Changes, Compare…, Finish Worktree, protection and the Log's graph, after a dialog that
 * lists these. Kept in Stashwick's config; git is not changed.
 */
export async function useAsBaseBranch(b: BranchInfo) {
  const r = repo()
  if (!r || b.kind !== 'remote') return
  const current = app.branches.find((x) => x.base)
  const local = b.remote ? b.name.slice(b.remote.length + 1) : b.name
  const repoLabel = repoName(baseKey(r))
  const intro = current
    ? t('actions.useAsBaseIntro', { repo: repoLabel, branch: b.name, current: current.name })
    : t('actions.useAsBaseIntroNone', { repo: repoLabel, branch: b.name })
  // Finish Worktree merges into a local branch: without one of this name it keeps its target (see local_base)
  const noLocal = app.branches.some((x) => x.kind === 'local' && x.name === local) ? '' : `\n\n${t('actions.useAsBaseNoLocal', { local })}`
  // the automatic base, when it is a remote branch, is protected whatever the choice
  const note =
    current?.kind === 'remote'
      ? t('actions.useAsBaseNoteKept', { current: current.name, branch: b.name })
      : t('actions.useAsBaseNote', { branch: b.name })
  const ok = await confirm(
    t('actions.useAsBaseTitle', { branch: b.name }),
    `${intro}\n${t('actions.useAsBaseChanges', { local })}${noLocal}\n\n${note}`,
    t('actions.useAsBase'),
  )
  if (ok && repo() === r) await setChosenBase(r, b.name)
}

/** Reset Base Branch to Automatic: the current repository finds its base branch again (origin/HEAD, then main/master). */
export async function resetBaseBranch() {
  const r = repo()
  if (r) await setChosenBase(r, null)
}

// ───────── review a worktree ─────────

/**
 * Review Changes: the Compare tab for a worktree (or any checkout) with A = its base branch (the
 * one chosen with Use as Base Branch…, else the remote's default branch, else main/master: see
 * repo_details) and B = its working tree, since the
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
  if (!base) toast('info', t('actions.noBaseBranch'), 7000)
  app.worktreesOpen = false
  await openCompare(path, base ?? 'HEAD', null, 'merge-base')
}

// ───────── finish a worktree ─────────

const methodLabel = (m: FinishMethod) =>
  m === 'merge' ? t('actions.methodMerge') : m === 'squash' ? t('actions.methodSquash') : t('actions.methodRebase')

/** Squash message offered: the only subject, or the oldest as the title with every subject listed. */
function squashMessage(branch: string, subjects: string[]) {
  if (subjects.length <= 1) return subjects[0] ?? branch
  return `${subjects[0]}\n\n${subjects.map((x) => `* ${x}`).join('\n')}`
}

/** Where the target is updated, for the dialogs. */
function finishWhere(p: FinishPlan) {
  const target = p.target ?? ''
  if (p.targetCheckout) return t('actions.finishWhereCheckedOut', { target, checkout: repoName(p.targetCheckout) })
  if (p.mainProblem) return t('actions.finishWhereMainProblem', { target, problem: p.mainProblem })
  return p.mainBranch
    ? t('actions.finishWhereMain', { target, mainBranch: p.mainBranch })
    : t('actions.finishWhereMainDetached', { target })
}

/** Show why a worktree can't be finished; with uncommitted changes, offer to open it to commit. */
async function finishRefused(path: string, p: FinishPlan, reasons: string[]) {
  const message = t('actions.cantFinish', { worktree: repoName(path), reasons: reasons.map((r) => `• ${r}`).join('\n') })
  if (p.dirty && p.problems.length === 1) {
    if (await confirm(t('actions.finishWorktree'), message, t('actions.openToCommit'))) {
      await openWorktree(path)
      app.view = 'commit'
    }
  } else await dialog({ title: t('actions.finishWorktree'), message, ok: t('common.ok'), cancel: null })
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
  if (!targets.length) return finishRefused(path, plan, [t('actions.noOtherBranch', { branch })])
  const warn = plan.targetProblems.length ? `\n\n⚠ ${plan.targetProblems.join('\n⚠ ')}` : ''
  const res = await dialog({
    title: t('actions.finishWorktreeTitle', { worktree: repoName(path) }),
    message:
      (plan.target
        ? t('actions.finishLand', { branch, count: plan.ahead, target: plan.target })
        : t('actions.finishLandNoTarget', { branch, count: plan.ahead })) +
      '\n' +
      t('actions.finishMethodsHelp', { branch }) +
      '\n\n' +
      (plan.target ? finishWhere(plan) + '\n' : '') +
      t('actions.finishConflictNote') +
      warn,
    detail: plan.subjects.length ? plan.subjects.join('\n') : undefined,
    fields: [
      {
        key: 'target',
        label: t('actions.targetBranch'),
        type: 'select',
        value: plan.target && targets.includes(plan.target) ? plan.target : targets[0],
        options: targets.map((b) => ({ value: b, label: b === plan.base ? t('actions.baseBranchOption', { branch: b }) : b })),
      },
      {
        key: 'method',
        label: t('actions.method'),
        type: 'select',
        value: 'merge',
        options: (['merge', 'squash', 'rebase'] as FinishMethod[]).map((m) => ({ value: m, label: methodLabel(m) })),
      },
      { key: 'noFf', label: t('actions.finishNoFf'), type: 'checkbox', value: true },
      { key: 'remove', label: t('actions.finishRemove'), type: 'checkbox', value: true },
      { key: 'deleteBranch', label: t('actions.finishDeleteBranch', { branch }), type: 'checkbox', value: true },
      { key: 'push', label: t('actions.finishPush'), type: 'checkbox', value: false },
    ],
    ok: t('actions.continueEllipsis'),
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
  if (res.remove && plan.locked) return toast('error', t('actions.worktreeLockedUntick', { worktree: repoName(path) }))
  if (deleteBranch && !res.remove) {
    deleteBranch = false
    toast('info', t('actions.branchKept', { branch }))
  }
  // decided by the backend (finish_plan), which does what it says
  const checkoutMain = method === 'merge' ? (noFf ? plan.mainCheckout.mergeNoFf : plan.mainCheckout.merge) : plan.mainCheckout[method]
  if (checkoutMain && plan.mainProblem)
    return finishRefused(path, plan, [t('actions.mainCantCheckout', { target, problem: plan.mainProblem })])
  let message = ''
  if (method === 'squash' && plan.ahead > 0) {
    const m = await dialog({
      title: t('actions.squashIntoTitle', { branch, target }),
      message:
        t('actions.squashIntoMessage', { target, count: plan.ahead }) +
        ' ' +
        finishWhere(plan) +
        (deleteBranch ? '\n' + t('actions.squashDeleteNote', { branch, target }) : ''),
      fields: [{ key: 'message', label: t('actions.commitMessage'), type: 'textarea', value: squashMessage(branch, plan.subjects) }],
      ok: t('actions.squashAndFinish'),
    })
    if (!m) return
    message = String(m.message ?? '')
    if (!message.trim()) return toast('error', t('actions.emptyMessage'))
  } else if (checkoutMain && target !== plan.base) {
    const msg = plan.mainBranch
      ? t('actions.checkoutInMainConfirm', { target, mainBranch: plan.mainBranch })
      : t('actions.checkoutInMainConfirmDetached', { target })
    if (!(await confirm(t('actions.finishWorktree'), msg, t('common.continue')))) return
  }

  // run the branch and worktree commands from the target's checkout (or the main worktree), never from the worktree itself
  const home = plan.targetCheckout ?? plan.main
  const cur = repo()
  if (res.remove && home && cur && samePath(cur, path)) await openWorktree(home)
  const name = repoName(path)
  let result: FinishResult | undefined
  const fp = { worktree: name, branch, target }
  const finishTitle =
    method === 'merge'
      ? t('actions.opFinishMerge', fp)
      : method === 'squash'
        ? t('actions.opFinishSquash', fp)
        : t('actions.opFinishRebase', fp)
  await op(
    finishTitle,
    async () => {
      result = await api.finishWorktree(path, target, method, noFf, message)
      return result.log
    },
    { affects: [path] },
  ) // started from the sidebar, the active repository may be another one
  if (!result) return
  if (result.stopped) {
    const where = result.stopped
    if (!samePath(repo() ?? '', where)) await openWorktree(where)
    app.view = 'commit'
    const wp = { worktree: repoName(where) }
    const stopped =
      method === 'rebase'
        ? t('actions.stoppedRebase', wp)
        : method === 'squash'
          ? t('actions.stoppedSquash', wp)
          : t('actions.stoppedMerge', wp)
    const again = method === 'rebase' ? t('actions.stoppedAgainRebase', { branch, target }) : t('actions.stoppedAgain', { branch })
    await dialog({
      title: t('actions.finishStopped'),
      message: `${stopped}\n\n${again}`,
      ok: t('common.ok'),
      cancel: null,
    })
    return
  }
  const at = result.checkout ?? plan.main
  const affects = [at ?? path]
  const bt = { branch, target }
  const done = [
    !plan.ahead
      ? t('actions.doneAlreadyHad', bt)
      : method === 'merge'
        ? t('actions.doneMerged', bt)
        : method === 'squash'
          ? t('actions.doneSquashed', bt)
          : t('actions.doneRebased', bt),
  ]
  if (res.remove && at) {
    const ok = await removeWorktreeAt(at, path, affects)
    if (ok === undefined) {
      deleteBranch = false
      done.push(t('actions.doneKept', { branch }))
    } else {
      forgetRepoPath(path, at)
      done.push(t('actions.doneRemoved'))
    }
  }
  if (deleteBranch && at) {
    const ok = await op(
      t('actions.opDeleteBranch', { branch }),
      () => api.finishDeleteBranch(at, branch, target, method === 'squash' && plan.ahead > 0),
      { affects },
    )
    if (ok !== undefined) done.push(t('actions.doneDeleted', { branch }))
  }
  if (res.push) {
    const ok = await op(
      t('actions.pushTitle', { branch: target }),
      (_, cancel) => api.push(at ?? path, target, false, false, null, cancel),
      { affects, cancellable: true },
    )
    if (ok !== undefined) done.push(t('actions.donePushed', { branch: target }))
  }
  toast('success', done.join(', '))
}

/** Whether a merge / rebase / cherry-pick / revert is stopped in the current repository: Merge and Rebase wait for it. */
const stopped = () => !!app.status?.state.kind

/** Context-menu items for a tag (Branches popup, Log branch tree). */
export function tagMenuItems(tag: TagRef, extra: (MenuItem | '-')[] = []): (MenuItem | '-')[] {
  const cur = app.status?.branch
  const items: (MenuItem | '-')[] = [
    { label: t('actions.checkoutEllipsis'), action: () => checkoutTag(tag) },
    { label: t('actions.newBranchFromRef', { ref: tag.name }), action: () => newBranch(tag.name, tag.name) },
  ]
  if (cur)
    items.push({
      label: t('actions.mergeRefInto', { ref: tag.name, current: cur }),
      disabled: stopped(),
      action: () => mergeInto(tag.name),
    })
  items.push(
    '-',
    { label: t('actions.showInLog'), action: () => showInLog(tag.hash, `refs/tags/${tag.name}`) },
    { label: t('actions.compareWithCurrent'), action: () => compareWithCurrent(tag.name) },
    { label: t('actions.copyName'), action: () => copyName(tag.name) },
    { label: t('actions.pushTagEllipsis'), action: () => pushTag(tag) },
    ...extra,
    '-',
    { label: t('actions.deleteEllipsis'), danger: true, action: () => deleteTag(tag) },
    { label: t('actions.deleteOnRemoteEllipsis'), danger: true, action: () => deleteRemoteTag(tag) },
  )
  return items
}

/** Open in Editor for a file of a past commit or a compared revision: it opens the working-tree
 * file, greyed out when the working tree has no such file. */
export function openInEditorItem(path: string, root = repo() ?? ''): MenuItem {
  const there = root ? api.pathExists(root, path).catch(() => false) : Promise.resolve(false)
  return { label: t('actions.openInEditor'), disabled: there.then((t) => !t), action: () => openInEditor([path], root) }
}

/**
 * Copy Path/Reference (as in IntelliJ IDEA): a submenu that copies, for files given by their paths
 * from the repository `root`:
 * - the absolute path, the file name;
 * - the path from the content root (the module folder, see `api.contentRoots`), from the source
 *   root (`src/main/java`…, see `sourceRoot`) and from the repository root;
 * - the Copy Reference (`com.acme.Foo`) of a JVM source file.
 * Several files are copied one per line (each once). Each item shows what it copies (the first
 * file's); an item that doesn't apply to every file is left out (e.g. the path from the content root
 * of a folder that is a module itself). Folders (a nested repository, an untracked folder) may be
 * listed with a trailing `/`, which is dropped. The content roots are looked up when the submenu is
 * first opened.
 */
export function copyPathMenu(selected: string[], root = repo() ?? ''): MenuItem {
  const paths = [...new Set(selected.map((p) => p.replace(/\/+$/, '')))]
  const hint = (values: string[]) => elide(values[0] + (values.length > 1 ? ` (+${values.length - 1})` : ''))
  /** an item, or nothing when a file has no such value (or an empty one) */
  const item = (label: string, values: (string | null)[]): MenuItem[] =>
    values.every((v): v is string => !!v) ? [{ label, hint: hint(values), action: () => copyValues(values) }] : []
  const copyValues = (values: string[]) => {
    const name = hint(values)
    copyName(values.join('\n'), { copied: t('store.copied', { name }), failed: t('store.copyFailed', { name }) })
  }
  const after = (dir: string, p: string) => (dir ? p.slice(dir.length + 1) : p)

  const load = async (): Promise<(MenuItem | '-')[]> => {
    const none = paths.map(() => '')
    const dirs = root ? await api.contentRoots(root, paths).catch(() => none) : none
    const fromContent = paths.map((p, i) => after(dirs[i], p))
    const fromSource = fromContent.map((p) => {
      const s = sourceRoot(p)
      return s === null ? null : after(s, p)
    })
    return [
      ...item(
        t('actions.copyAbsolutePath'),
        paths.map((p) => (root ? joinPath(root, p) : null)),
      ),
      ...item(
        t('actions.copyFileName'),
        paths.map((p) => splitPath(p).name),
      ),
      '-',
      ...item(t('actions.copyPathFromContentRoot'), fromContent),
      ...item(t('actions.copyPathFromSourceRoot'), fromSource),
      ...item(t('actions.copyPathFromRoot'), paths),
      '-',
      ...item(t('actions.copyReference'), fromContent.map(jvmReference)),
    ]
  }
  let items: Promise<(MenuItem | '-')[]> | undefined
  // a failed load is tried again when the submenu next opens
  const retry = (e: unknown): never => {
    items = undefined
    throw e
  }
  return { label: t('actions.copyPathReference'), disabled: !paths.length, submenu: () => (items ??= load().catch(retry)) }
}
/** A long path cut at the front, keeping the end (the file name), for a menu hint. */
const elide = (s: string, max = 48) => (s.length > max ? '…' + s.slice(s.length - max + 1) : s)

/** Copy Name / Copy Branch Name / Copy Path for a checkout; Copy Branch Name is disabled without a branch (detached, unknown). */
export function copyItems(path: string, branch?: string | null): MenuItem[] {
  return [
    { label: t('actions.copyName'), action: () => copyName(repoName(path)) },
    { label: t('actions.copyBranchName'), disabled: !branch, action: () => copyName(branch!) },
    { label: t('actions.copyPath'), action: () => copyName(path) },
  ]
}

/**
 * Context-menu items for a worktree or checkout at `path` (Worktrees panel, sidebar, Overview):
 * `open`, Open in Editor, Open in Terminal, Copy Name / Branch Name / Path, then `extra`, Review Changes, Finish Worktree… and `tail`.
 * `branch` is the checked-out branch, for Copy Branch Name.
 * The `no…` flags disable an item (`noFolder`, the folder is gone: Open in Editor and Open in Terminal); `beforeFinish` runs before Finish Worktree.
 */
export function worktreeMenuItems(
  path: string,
  o: {
    open: MenuItem
    branch?: string | null
    noFolder?: boolean
    noReview?: boolean
    noFinish?: boolean
    beforeFinish?: () => void
    extra?: (MenuItem | '-')[]
    tail?: (MenuItem | '-')[]
  },
): (MenuItem | '-')[] {
  return [
    o.open,
    { label: t('actions.openInEditor'), disabled: o.noFolder, action: () => openInEditor([path]) },
    { label: t('actions.openInTerminal'), disabled: o.noFolder, action: () => openInTerminal(path) },
    ...copyItems(path, o.branch),
    '-',
    ...(o.extra ?? []),
    { label: t('actions.reviewChanges'), disabled: o.noReview, action: () => reviewWorktree(path) },
    {
      label: t('actions.finishWorktreeEllipsis'),
      disabled: o.noFinish,
      action: () => {
        o.beforeFinish?.()
        finishWorktree(path)
      },
    },
    ...(o.tail ?? []),
  ]
}

export async function resetTo(hash: string) {
  const cur = app.status?.branch ?? 'HEAD'
  const r = await dialog({
    title: t('actions.resetTitle', { branch: cur, hash: short(hash) }),
    fields: [
      {
        key: 'mode',
        label: t('actions.mode'),
        type: 'select',
        value: 'mixed',
        options: [
          { value: 'soft', label: t('actions.resetSoft') },
          { value: 'mixed', label: t('actions.resetMixed') },
          { value: 'keep', label: t('actions.resetKeep') },
          { value: 'hard', label: t('actions.resetHard') },
        ],
      },
    ],
    ok: t('actions.reset'),
    danger: true,
  })
  if (r) await op(t('actions.opReset', { mode: r.mode }), (x) => api.reset(x, hash, r.mode as ResetMode))
}

/**
 * Which of `hashes` are already on the current branch's upstream (rewriting them needs a force push).
 * null when there is no upstream or it can't be read.
 */
async function pushedOf(r: string, hashes: string[]) {
  const upstream = app.status?.upstream
  if (!upstream) return null
  const unpushed = await api.log(r, { branches: [`${upstream}..HEAD`], skip: 0, limit: 0 }).catch(() => null)
  if (!unpushed) return null
  const set = new Set(unpushed.map((c) => c.hash))
  return { upstream, pushed: hashes.filter((h) => !set.has(h)) }
}

/** Edit the message of a commit on the current branch (HEAD is amended, older ones rebased). */
export async function rewordCommit(c: Commit) {
  const r = repo()
  if (!r) return
  // F2 reaches it for any commit (the menus leave it out for these; the backend refuses them too)
  if (c.protected) return toast('error', t('actions.protectedCommit', { hash: short(c.hash) }))
  let message: string
  try {
    message = (await api.commitDetail(r, c.hash)).message
  } catch (e) {
    return toast('error', String(e))
  }
  const isHead = app.status?.head === c.hash
  const p = await pushedOf(r, [c.hash])
  const warning = p?.pushed.length ? t('actions.pushedWarningEdit', { upstream: p.upstream }) : ''
  const res = await dialog({
    title: t('actions.editMessageTitle', { hash: short(c.hash) }),
    message: [isHead ? '' : t('actions.commitsRewritten'), warning].filter(Boolean).join('\n') || undefined,
    fields: [{ key: 'message', label: t('actions.commitMessage'), type: 'textarea', value: message }],
    ok: t('common.save'),
  })
  if (!res) return
  const msg = String(res.message ?? '')
  if (!msg.trim()) return toast('error', t('actions.emptyMessage'))
  if (msg.trim() === message.trim()) return
  await op(t('actions.opEditMessage', { hash: short(c.hash) }), (x) => api.reword(x, c.hash, msg), { success: t('actions.messageUpdated') })
}

/**
 * Squash commits of the current branch into one. `commits` newest first (Log order);
 * they don't have to be adjacent (later ones are moved up to the oldest, like IntelliJ).
 */
export async function squashCommits(commits: Commit[]) {
  const r = repo()
  if (!r || commits.length < 2) return
  if (commits.some((c) => c.parents.length > 1)) return toast('error', t('actions.mergeCommitsNoSquash'))
  const oldestFirst = [...commits].reverse()
  let messages: string[]
  try {
    messages = await Promise.all(oldestFirst.map((c) => api.commitDetail(r, c.hash).then((d) => d.message)))
  } catch (e) {
    return toast('error', String(e))
  }
  const p = await pushedOf(
    r,
    commits.map((c) => c.hash),
  )
  const warning = p?.pushed.length ? '\n' + t('actions.pushedWarningSquash', { upstream: p.upstream }) : ''
  const res = await dialog({
    title: t('actions.squashTitle', { count: commits.length }),
    message: t('actions.squashExplain') + warning,
    detail: oldestFirst.map((c) => `${short(c.hash)}  ${c.subject}`).join('\n'),
    fields: [{ key: 'message', label: t('actions.commitMessage'), type: 'textarea', value: messages.join('\n\n') }],
    ok: t('actions.squash'),
  })
  if (!res) return
  const message = String(res.message ?? '')
  if (!message.trim()) return toast('error', t('actions.emptyMessage'))
  await op(
    t('actions.opSquash', { count: commits.length }),
    (x) =>
      api.squash(
        x,
        commits.map((c) => c.hash),
        message,
      ),
    {
      success: t('actions.squashed', { count: commits.length }),
    },
  )
}

/** Open the Interactive Rebase dialog for the commits from `c` (inclusive) to HEAD. */
export async function interactiveRebaseFrom(c: Commit) {
  const r = repo()
  if (!r) return
  if (app.status?.state.kind) return toast('error', t('actions.finishCurrentFirst'))
  let commits
  try {
    commits = await api.rebasePlan(r, c.hash)
  } catch (e) {
    return toast('error', String(e))
  }
  const p = await pushedOf(
    r,
    commits.map((x) => x.hash),
  )
  app.rebase = { repo: r, from: c.hash, commits, upstream: p?.upstream ?? null, pushed: p?.pushed ?? [] }
}

/**
 * Run the interactive rebase planned in the dialog. Returns false when nothing happened
 * (the dialog stays open to fix the plan); true when it ran, stopped at an `edit` line or a conflict.
 */
export async function runInteractiveRebase(from: string, steps: RebaseStep[]) {
  const n = steps.length
  let failed = false
  const res = await op(t('actions.opInteractiveRebase', { count: n }), (x) => api.interactiveRebase(x, from, steps), {
    handled: () => ((failed = true), false),
  })
  const stopped = app.status?.state.kind === 'rebasing'
  if (res !== undefined) {
    if (stopped) toast('info', t('actions.rebaseStoppedEdit'), 9000)
    else toast('success', t('actions.rebaseFinished'))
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
  if (o.conflicts) return (toast('error', t('actions.resolveConflictsFirst')), false)
  const merging = st.state.kind === 'merging'
  if (!o.staged && !o.amend) {
    if (!o.unstaged.length && !st.state.kind) return (toast('info', t('actions.nothingToCommit')), false)
    if (o.unstaged.length) {
      if (
        !(await confirm(
          t('actions.nothingStagedTitle'),
          t('actions.nothingStaged', { count: o.unstaged.length }),
          t('actions.stageAllCommit'),
        ))
      )
        return false
      if ((await op(t('actions.opStageAll'), (r) => api.stage(r, o.unstaged))) === undefined) return false
    }
  }
  if (!message.trim() && !o.amend && !merging) return (toast('error', t('actions.enterMessage')), false)
  const res = await op(o.amend ? t('actions.opAmend') : t('actions.opCommit'), (r) =>
    !message.trim() && merging ? api.sequencer(r, 'merge', 'continue') : api.commit(r, message, o.amend, o.signoff),
  )
  if (res === undefined) return false
  toast('success', o.amend ? t('actions.amended') : t('actions.committed'))
  if (o.andPush) await pushDialog(null, o.amend)
  return true
}

/** Undo the last commit (HEAD): soft reset, so its changes are staged again. */
export async function undoCommit(c: Commit) {
  const st = app.status
  // HEAD is on its upstream when nothing is ahead of it
  if (
    st?.upstream &&
    !st.ahead &&
    !(await confirm(
      t('actions.undoCommit'),
      t('actions.undoPushedConfirm', { hash: short(c.hash), upstream: st.upstream }),
      t('actions.undoCommit'),
      true,
    ))
  )
    return
  await op(t('actions.opUndoCommit', { hash: short(c.hash) }), (x) => api.undoCommit(x, c.hash), { success: t('actions.commitUndone') })
}

/** Fold the staged changes into commit `c` (HEAD is amended, an older commit rewritten with the ones after it). */
export async function fixupCommit(c: Commit) {
  const r = repo()
  if (!r) return
  const staged = stagedFiles()
  if (!staged.length) return toast('info', t('actions.stageFirst'))
  const isHead = app.status?.head === c.hash
  const p = await pushedOf(r, [c.hash])
  const ok = await confirm(
    t('actions.fixupTitle', { hash: short(c.hash) }),
    [
      t('actions.fixupConfirm', { count: staged.length, subject: c.subject }),
      isHead ? '' : t('actions.fixupRewritten'),
      p?.pushed.length ? t('actions.pushedWarningFixup', { upstream: p.upstream }) : '',
    ]
      .filter(Boolean)
      .join('\n'),
    t('actions.fixup'),
    false,
    staged.map((f) => f.path).join('\n'),
  )
  if (ok) await op(t('actions.fixupTitle', { hash: short(c.hash) }), (x) => api.fixupCommit(x, c.hash), { success: t('actions.fixedUp') })
}

/** Run `f` on the current repository; an error becomes a toast. */
async function withRepo(f: (r: string) => Promise<unknown>) {
  const r = repo()
  if (r) await f(r).catch((e) => toast('error', String(e)))
}

/**
 * Create Pull Request: open the hosting site's page for a new pull request from local branch
 * `branch` into the base branch. When the branch isn't pushed (or has commits that aren't), offer
 * to push it first.
 */
export async function createPullRequest(branch: string) {
  const r = repo()
  if (!r) return
  const link = await api.pullRequestLink(r, branch).catch((e) => void toast('error', String(e)))
  if (!link) return
  if (link.unpushed !== 0) {
    const res = await dialog({
      title: t('actions.createPullRequest'),
      message:
        link.unpushed === null
          ? t('actions.prNotOnRemote', { branch, remote: link.remote })
          : t('actions.prUnpushed', { branch, remote: link.remote, count: link.unpushed }),
      ok: t('actions.pushEllipsis'),
      alt: { label: t('actions.prOpenAnyway') },
    })
    if (!res) return
    if (!res.alt) {
      await pushDialog(branch)
      // opened only once the push went through
      const after = await api.pullRequestLink(r, branch).catch(() => null)
      if (after?.unpushed !== 0) return
    }
  }
  await api.openUrl(link.url).catch((e) => toast('error', String(e)))
}

/** Open the commit's page on the remote (GitHub, GitLab, Bitbucket…) in the browser. */
export const openCommitOnRemote = (c: Commit) => withRepo((r) => api.openCommitOnRemote(r, c.hash))
/** `message`: the full message when the caller already has it; else it's loaded (the log row has only the subject) */
export const copyCommitMessage = (c: Commit, message?: string) =>
  withRepo(async (r) =>
    copyName(message ?? (await api.commitDetail(r, c.hash)).message, {
      copied: t('actions.copiedCommitMessage'),
      failed: t('actions.copyCommitMessageFailed'),
    }),
  )
/** the commit as a patch that `git am` can apply */
export const copyCommitPatch = (c: Commit) =>
  withRepo(async (r) =>
    copyName(await api.commitPatch(r, c.hash), { copied: t('actions.copiedCommitPatch'), failed: t('actions.copyCommitPatchFailed') }),
  )

/**
 * Cherry-pick or revert `c`. `ask`: with options (record origin, don't commit); a merge commit
 * always asks which parent its changes are taken relative to. `describe`: how a parent is shown
 * (its subject and branch when the caller knows them).
 */
export async function pickCommit(kind: 'pick' | 'revert', c: Commit, ask = false, describe: (hash: string) => string = short) {
  const merge = c.parents.length > 1
  let options: PickOptions = {}
  if (ask || merge) {
    const fields: Field[] = []
    if (kind === 'pick') fields.push({ key: 'recordOrigin', label: t('actions.pickRecordOrigin'), type: 'checkbox', value: false })
    fields.push({ key: 'noCommit', label: t('actions.pickNoCommit'), type: 'checkbox', value: false })
    if (merge)
      fields.push({
        key: 'mainline',
        label: t('actions.pickParent'),
        type: 'select',
        value: '1',
        options: c.parents.map((p, i) => ({
          value: String(i + 1),
          label: t('actions.pickParentOption', { n: i + 1, commit: describe(p) }),
        })),
      })
    const res = await dialog({
      title: kind === 'pick' ? t('actions.pickTitle', { hash: short(c.hash) }) : t('actions.revertTitle', { hash: short(c.hash) }),
      message: merge ? t('actions.pickMergeHelp') : undefined,
      fields,
      ok: kind === 'pick' ? t('log.cherryPick') : t('log.revertCommit'),
    })
    if (!res) return
    options = { recordOrigin: !!res.recordOrigin, noCommit: !!res.noCommit, mainline: merge ? Number(res.mainline) : null }
  }
  const title = kind === 'pick' ? t('actions.opCherryPick', { hash: short(c.hash) }) : t('actions.opRevert', { hash: short(c.hash) })
  await op(title, (r) => (kind === 'pick' ? api.cherryPick(r, c.hash, options) : api.revert(r, c.hash, options)), {
    success: options.noCommit ? t('actions.pickStaged') : undefined,
  })
}

/** Resolve a conflicted file with one side's version (or its deletion). True when it worked. */
export async function acceptSide(path: string, side: 'ours' | 'theirs') {
  return (
    (await op(side === 'ours' ? t('actions.opAcceptOurs', { path }) : t('actions.opAcceptTheirs', { path }), (r) =>
      api.acceptSide(r, path, side),
    )) !== undefined
  )
}

export async function sequencer(action: SequencerAction) {
  const kind = app.status?.state.kind
  const opName = kind && stateOp[kind]
  if (!opName) return
  if (
    action === 'abort' &&
    !(await confirm(t('actions.abortTitle', { op: opName }), t('actions.abortConfirm', { op: opName }), t('common.abort'), true))
  )
    return
  await op(`${opName} --${action}`, (r) => api.sequencer(r, opName, action))
}

export async function stashChanges() {
  const r = await dialog({
    title: t('actions.stashTitle'),
    fields: [
      { key: 'message', label: t('actions.message'), type: 'text' },
      { key: 'untracked', label: t('actions.includeUntracked'), type: 'checkbox', value: true },
    ],
    ok: t('actions.stash'),
  })
  if (r) await op(t('actions.stash'), (x) => api.stashPush(x, r.message ?? '', !!r.untracked), { success: t('actions.changesStashed') })
}

/** Context-menu items for a local or remote branch, shared by the Log branch tree and Branches popup (tags: tagMenuItems). */
export function branchMenuItems(b: BranchInfo, extra: (MenuItem | '-')[] = []): (MenuItem | '-')[] {
  const cur = app.status?.branch
  const isCur = b.kind === 'local' && b.current
  const items: (MenuItem | '-')[] = []
  if (!isCur) items.push({ label: t('actions.checkout'), action: () => checkout(b) })
  items.push({ label: t('actions.newBranchFromRef', { ref: b.name }), action: () => newBranch(b.name, b.name) })
  if (!isCur && cur) {
    items.push(
      '-',
      { label: t('actions.mergeRefInto', { ref: b.name, current: cur }), disabled: stopped(), action: () => mergeInto(b.name) },
      { label: t('actions.rebaseOntoRef', { ref: b.name, current: cur }), disabled: stopped(), action: () => rebaseOnto(b.name) },
    )
  }
  const wt = otherWorktree(b)
  if (wt) items.unshift({ label: t('actions.openWorktreeNamed', { worktree: repoName(wt) }), action: () => openWorktree(wt) }, '-')
  if (!isCur && !wt) items.push({ label: t('actions.checkoutInNewWorktree'), action: () => newWorktree(b) })
  if (b.kind === 'remote' && cur) {
    items.push('-', { label: t('actions.pullRefInto', { ref: b.name, current: cur }), action: () => pullBranch(b) })
  }
  if (b.kind === 'remote') {
    const chosen = chosenBase(repo())
    items.push('-')
    if (chosen !== b.name) items.push({ label: t('actions.useAsBaseBranch'), action: () => useAsBaseBranch(b) })
    // on the chosen branch only; on all of them once it is gone (deleted on the remote), or there would be no way back
    if (chosen && (chosen === b.name || !app.branches.some((x) => x.kind === 'remote' && x.name === chosen)))
      items.push({ label: t('actions.resetBaseBranch'), action: () => resetBaseBranch() })
  }
  if (b.kind === 'local') {
    items.push('-')
    if (b.upstream && !b.gone)
      items.push({ label: isCur || otherWorktree(b) ? t('actions.pull') : t('actions.pullFfOnly'), action: () => pullBranch(b) })
    items.push(
      { label: t('actions.pushEllipsis'), action: () => pushDialog(b.name) },
      { label: t('actions.createPullRequestEllipsis'), action: () => createPullRequest(b.name) },
      { label: t('actions.renameEllipsis'), action: () => renameBranch(b) },
    )
  }
  items.push('-')
  if (!isCur) items.push({ label: t('actions.compareWithCurrent'), action: () => compareWithCurrent(b.name) })
  items.push({ label: t('actions.copyName'), action: () => copyName(b.name) }, ...extra)
  if (!isCur && !wt && !b.protected) items.push('-', { label: t('common.delete'), danger: true, action: () => deleteBranch(b) })
  // checked out in a linked worktree (this one or another): git can't delete it without removing that first
  else if (b.kind === 'local' && b.worktree && !samePath(b.worktree, listedRepo(repo()) ?? ''))
    items.push('-', { label: t('actions.deleteBranchAndWorktree'), danger: true, action: () => removeWorktreeOf(b) })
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
      { value: 'file', label: t('actions.ignoreFiles', { count: f.length, patterns: preview(f) }), patterns: f },
      { value: 'dir', label: t('actions.ignoreFolders', { count: d.length, patterns: preview(d) }), patterns: d },
      { value: 'ext', label: t('actions.ignoreExtensions', { count: e.length, patterns: preview(e) }), patterns: e },
    ].filter((c) => c.patterns.length)
  } catch (err) {
    return toast('error', String(err))
  }
  if (!choices.length) return
  const res = await dialog({
    title: t('actions.addToGitignore'),
    message: t('actions.ignoreRootNote'),
    fields: [
      {
        key: 'what',
        label: t('actions.ignore'),
        type: 'select',
        value: choices[0].value,
        options: choices.map(({ value, label }) => ({ value, label })),
      },
      {
        key: 'where',
        label: t('actions.writeTo'),
        type: 'select',
        value: 'shared',
        options: [
          { value: 'shared', label: t('actions.ignoreShared') },
          { value: 'local', label: t('actions.ignoreLocal') },
        ],
      },
    ],
    ok: t('common.add'),
  })
  const c = res && choices.find((x) => x.value === res.what)
  if (!c) return
  const local = res!.where === 'local'
  const out = await op(local ? t('actions.addToExclude') : t('actions.addToGitignore'), (x) => api.addToIgnore(x, c.patterns, local))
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
    title: from ? t('actions.newWorktreeFrom', { ref: kind === 'commit' ? short(from.name) : from.name }) : t('actions.newWorktree'),
    message: t('actions.newWorktreeExplain'),
    fields: [
      {
        key: 'mode',
        label: t('actions.branch'),
        type: 'select',
        value: mode === 'remote' && branchExists(local) ? 'existing' : mode,
        options: [
          { value: 'new', label: t('actions.wtModeNew') },
          { value: 'existing', label: t('actions.wtModeExisting') },
          { value: 'remote', label: t('actions.wtModeRemote') },
          { value: 'detached', label: t('actions.wtModeDetached') },
        ],
      },
      { key: 'branch', label: t('actions.wtBranchName'), type: 'text', value: mode === 'detached' ? '' : local, placeholder: 'feature/…' },
      { key: 'start', label: t('actions.wtStart'), type: 'text', value: mode === 'existing' ? '' : (from?.name ?? '') },
      { key: 'path', label: t('actions.wtFolder'), type: 'text', placeholder: joinPath(parentDir(main), `${base}-…`) },
      {
        key: 'copy',
        label: t('actions.wtCopy'),
        type: 'text',
        value: app.config.worktreeCopy[baseKey(r)] ?? '',
        placeholder: '.env  *.local.yml  .idea/',
      },
      { key: 'open', label: t('actions.wtOpen'), type: 'checkbox', value: true },
    ],
    ok: t('actions.createWorktree'),
  })
  if (!res) return
  const m = res.mode as WorktreeMode
  const branch = String(res.branch ?? '').trim()
  const start = String(res.start ?? '').trim()
  if (m !== 'detached' && !branch) return toast('error', t('actions.enterBranchName'))
  if (m === 'remote' && !start) return toast('error', t('actions.enterRemoteStart'))
  const tail = slug(m === 'detached' ? (start ? short(start) : 'detached') : branch) || 'worktree'
  // git runs in the repository, so a typed relative folder is taken from there; copy and open need it too
  const typed = String(res.path ?? '').trim()
  const path = typed ? resolvePath(r, typed) : joinPath(parentDir(main), `${base}-${tail}`)
  // remembered per repository, also when cleared
  const copy = String(res.copy ?? '').trim()
  if (copy !== (app.config.worktreeCopy[baseKey(r)] ?? '')) {
    app.config.worktreeCopy = withRepoEntry(app.config.worktreeCopy, r, copy || null)
    saveConfig()
  }
  const out = await op(t('actions.opAddWorktree', { worktree: repoName(path) }), (x) => api.worktreeAdd(x, path, m, branch, start), {
    success: copy ? undefined : t('actions.worktreeCreated', { path }),
  })
  if (out === undefined) return
  if (copy) {
    try {
      const n = await api.copyIgnored(r, path, copy.split(/\s+/))
      toast('success', t('actions.worktreeCreatedCopied', { path, count: n }))
    } catch (e) {
      toast('error', t('actions.worktreeCopyFailed', { path, error: String(e) }))
    }
  }
  if (res.open) await openWorktree(path)
}

/** git worktree remove, run in `main`; offers a force remove when it has local changes. undefined: not removed. */
async function removeWorktreeAt(main: string, path: string, affects?: string[]) {
  const name = repoName(path)
  let dirty = false
  const ok = await op(t('actions.opRemoveWorktree', { worktree: name }), () => api.worktreeAction(main, 'remove', path), {
    handled: (_, code) => (dirty = code === 'worktree-dirty'),
    affects,
  })
  if (
    !dirty ||
    !(await confirm(t('actions.worktreeDirtyTitle'), t('actions.worktreeDirty', { worktree: name }), t('actions.forceRemove'), true))
  )
    return ok
  return op(t('actions.opForceRemoveWorktree', { worktree: name }), () => api.worktreeAction(main, 'force-remove', path), { affects })
}

/** Remove a linked worktree and, if ticked in the dialog (it is by default), the branch it has checked out. */
export async function removeWorktree(w: Worktree) {
  const r = repo()
  if (!r || w.main) return
  const label = repoName(w.path)
  if (w.locked !== null)
    return toast(
      'error',
      w.locked
        ? t('actions.worktreeLockedReason', { worktree: label, reason: w.locked })
        : t('actions.worktreeLocked', { worktree: label }),
    )
  const branch = w.branch
  // the Sidebar may have just switched to this repository, its branch list not loaded yet: read it
  const branches = app.branches.length ? app.branches : await api.branches(r).catch(() => [])
  const up = branch ? deletableUpstream(branch, branches) : null
  const fields: Field[] = branch ? [{ key: 'branch', label: t('actions.alsoDeleteBranch', { branch }), type: 'checkbox', value: true }] : []
  if (up) fields.push({ key: 'remote', label: t('actions.alsoDeleteRemoteBranch', { branch: up }), type: 'checkbox', value: false })
  const res = await dialog({
    title: t('actions.removeWorktreeTitle'),
    message: branch ? t('actions.removeWorktreeConfirmBranch', { path: w.path }) : t('actions.removeWorktreeConfirm', { path: w.path }),
    fields,
    ok: t('common.remove'),
    danger: true,
  })
  if (!res) return
  // run from the main worktree (and step out of it first), so removing the worktree you are in also works
  const main = await mainWorktree(r)
  if (samePath(r, w.path)) await openWorktree(main)
  if ((await removeWorktreeAt(main, w.path)) === undefined) return
  forgetRepoPath(w.path, main)
  // the remote branch only goes when the local one is gone too (or was meant to stay)
  let keptLocal = false
  if (branch && res.branch) {
    if (await deleteBranchNamed(branch, 'local')) toast('success', t('actions.removedWorktreeAndBranch', { worktree: label, branch }))
    else keptLocal = true
  } else toast('success', t('actions.removedWorktree', { worktree: label }))
  if (up && res.remote && !keptLocal) await deleteBranchNamed(up, 'remote')
}

/** Branch menu: remove the linked worktree that has `b` checked out, and the branch with it. */
async function removeWorktreeOf(b: BranchInfo) {
  const r = repo()
  if (!r || !b.worktree) return
  const w = (await api.worktreeList(r).catch(() => [] as Worktree[])).find((x) => samePath(x.path, b.worktree!))
  if (!w || w.main) return toast('error', t('actions.notInLinkedWorktree', { branch: b.name }))
  await removeWorktree(w)
}

export async function lockWorktree(w: Worktree) {
  const worktree = repoName(w.path)
  if (w.locked !== null) return op(t('actions.opUnlockWorktree', { worktree }), (r) => api.worktreeAction(r, 'unlock', w.path))
  const reason = await promptText(t('actions.lockWorktreeTitle'), t('actions.lockReason'), '', t('actions.lock'))
  if (reason !== null) await op(t('actions.opLockWorktree', { worktree }), (r) => api.worktreeAction(r, 'lock', w.path, reason))
}

export async function moveWorktree(w: Worktree) {
  const to = await promptText(t('actions.moveWorktreeTitle'), t('actions.newFolder'), w.path, t('actions.move'))
  const r = repo()
  if (!r || !to || samePath(to, w.path)) return
  const main = await mainWorktree(r)
  const wasActive = samePath(r, w.path)
  if (wasActive) await openWorktree(main)
  const ok = await op(t('actions.opMoveWorktree', { worktree: repoName(w.path) }), () => api.worktreeAction(main, 'move', w.path, to))
  if (ok === undefined) return
  const dest = await api.openRepo(to).catch(() => to)
  for (const ws of app.config.workspaces) mapRepos(ws, (p) => (samePath(p, w.path) ? dest : p))
  if (wasActive) await openWorktree(dest)
  else saveConfig()
}

export async function pruneWorktrees() {
  await op(t('actions.opPruneWorktrees'), (r) => api.worktreeAction(r, 'prune', ''), { success: t('actions.prunedWorktrees') })
}

// ───────── remotes ─────────

export async function addRemote() {
  const r = repo()
  if (!r) return
  const existing = await api.remoteNames(r).catch(() => [] as string[])
  const res = await dialog({
    title: t('actions.addRemoteTitle'),
    fields: [
      { key: 'name', label: t('actions.name'), type: 'text', value: existing.length ? '' : 'origin', placeholder: 'upstream' },
      { key: 'url', label: t('actions.url'), type: 'text', placeholder: 'https://github.com/org/project.git' },
      { key: 'fetch', label: t('actions.fetchAfterAdding'), type: 'checkbox', value: true },
    ],
    ok: t('common.add'),
  })
  if (!res) return
  const name = String(res.name ?? '').trim()
  const url = String(res.url ?? '').trim()
  if (!name || !url) return toast('error', t('actions.enterNameAndUrl'))
  const ok = await op(t('actions.opAddRemote', { remote: name }), (x) => api.remoteAdd(x, name, url), {
    success: res.fetch ? undefined : t('actions.addedRemote', { remote: name }),
  })
  if (ok !== undefined && res.fetch) await fetchAll()
}

export async function renameRemote(rm: Remote) {
  const n = await promptText(
    t('actions.renameRemoteTitle', { remote: rm.name }),
    t('actions.renameRemoteLabel'),
    rm.name,
    t('common.rename'),
  )
  if (n && n !== rm.name)
    await op(t('actions.opRenameRemote', { remote: rm.name }), (x) => api.remoteRename(x, rm.name, n), {
      success: t('actions.renamedRemote', { remote: rm.name, newName: n }),
    })
}

export async function removeRemote(rm: Remote) {
  const msg = t('actions.removeRemoteConfirm', { remote: rm.name })
  if (!(await confirm(t('actions.removeRemoteTitle'), msg, t('common.remove'), true))) return
  await op(t('actions.opRemoveRemote', { remote: rm.name }), (x) => api.remoteRemove(x, rm.name), {
    success: t('actions.removedRemote', { remote: rm.name }),
  })
}

/** Change the fetch and push URL of a remote; only the fields that were edited are written. */
export async function editRemoteUrls(rm: Remote) {
  const url0 = rm.urls[0] ?? ''
  const push0 = rm.pushUrls[0] ?? ''
  const extra = [
    rm.urls.length > 1 ? t('actions.multipleFetchUrls', { count: rm.urls.length }) : '',
    rm.pushUrls.length > 1 ? t('actions.multiplePushUrls', { count: rm.pushUrls.length }) : '',
  ]
    .filter(Boolean)
    .join('\n')
  const res = await dialog({
    title: t('actions.changeUrlTitle', { remote: rm.name }),
    message: extra || undefined,
    fields: [
      { key: 'url', label: t('actions.url'), type: 'text', value: url0 },
      { key: 'push', label: t('actions.pushUrl'), type: 'text', value: push0 },
    ],
    ok: t('common.save'),
  })
  if (!res) return
  const url = String(res.url ?? '').trim()
  const push = String(res.push ?? '').trim()
  if (!url) return toast('error', t('actions.urlEmpty'))
  if (url === url0 && push === push0) return
  await op(
    t('actions.changeUrlTitle', { remote: rm.name }),
    async (x) => {
      const out: string[] = []
      if (url !== url0) out.push(await api.remoteSetUrl(x, rm.name, url, false))
      if (push !== push0) out.push(await api.remoteSetUrl(x, rm.name, push, true))
      return out.filter(Boolean).join('\n')
    },
    { success: t('actions.updatedRemote', { remote: rm.name }) },
  )
}

// ───────── clone / init ─────────

/** Clone a repository into a folder, add it to the workspace and select it. */
export async function cloneRepository() {
  // default parent: the last one used, else the folder next to the active (or first) repo
  const near = repo() ?? workspace().repos[0]
  const res = await dialog({
    title: t('actions.cloneTitle'),
    message: t('actions.cloneExplain'),
    fields: [
      { key: 'url', label: t('actions.repoUrl'), type: 'text', placeholder: 'https://github.com/org/project.git' },
      { key: 'parent', label: t('actions.cloneInto'), type: 'folder', value: app.config.cloneParent || (near ? parentDir(near) : '') },
      { key: 'name', label: t('actions.cloneFolderName'), type: 'text', placeholder: 'project' },
    ],
    ok: t('actions.clone'),
  })
  if (!res) return
  const url = String(res.url ?? '').trim()
  const parent = String(res.parent ?? '').trim()
  if (!url) return toast('error', t('actions.enterCloneUrl'))
  if (!parent) return toast('error', t('actions.chooseCloneFolder'))
  let name = String(res.name ?? '').trim()
  if (!name) name = await api.cloneDirName(url)
  const path = joinPath(parent, name)
  app.config.cloneParent = parent
  saveConfig()
  const out = await op(t('actions.opClone', { name }), () => api.cloneRepo(parent, url, name), {
    global: true,
    success: t('actions.clonedInto', { path }),
  })
  if (out === undefined) return
  await addRepoPaths([path], true)
  await openWorktree(path)
}

/** Run `git init` in a folder (or just add it if it already is a repository) and select it. */
export async function initRepository() {
  const dir = await open({ directory: true, title: t('actions.chooseInitFolder') })
  if (!dir || Array.isArray(dir)) return
  const title = t('actions.opInit', { name: repoName(dir) })
  let inside = ''
  let out = await op(title, () => api.initRepo(dir, false), {
    global: true,
    handled: (e, code) => !!(inside = code === 'inside-repository' ? e : ''),
  })
  if (inside) {
    if (!(await confirm(t('actions.insideRepoTitle'), t('actions.insideRepo', { error: inside }), t('actions.createRepository')))) return
    out = await op(title, () => api.initRepo(dir, true), { global: true })
  }
  if (out === undefined) return
  await addRepoPaths([dir])
  await openWorktree(dir)
}
