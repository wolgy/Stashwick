// Fetch, pull and push: of the active repository, and of a whole workspace or section (Fetch All, Pull All).
import { listen } from '@tauri-apps/api/event'
import {
  api,
  type BranchInfo,
  type BulkProgress,
  type BulkResult,
  type Commit,
  type ErrorCode,
  type PullGroup,
  type PushDiagnosis,
} from './api'
import {
  app,
  op,
  opOutcome,
  newOpId,
  cancelDone,
  dialog,
  confirm,
  repo,
  toast,
  workspace,
  logConsole,
  refreshAll,
  visibleWorktrees,
} from './store.svelte'
import { t } from './i18n'
import { reposIn, sectionById } from './sections'
import { repoName } from './paths'
import { short } from './ui'
import { bulkToast, isQuiet, outcomeTitle } from './bulkReport'
import { noteFetched } from './autoFetch'
import { addRemote, currentLabel, otherWorktree } from './actions'

// ───────── fetch / pull ─────────

export async function fetchAll() {
  const r = repo()
  if (r) await fetchRemotes(r, t('actions.fetchedAll'))
}

/** Fetch every remote of repository (or worktree) `r`; whether it did. `success`: the toast then. */
export async function fetchRemotes(r: string, success?: string) {
  const out = await op(t('actions.opFetch'), (x, cancel) => api.fetch(x, cancel), { repo: r, success, cancellable: true })
  if (out === undefined) return false
  noteFetched(r)
  return true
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
    const p = { branch: b.name, current: currentLabel() }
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
    for (const r of res) if (r.fetched) noteFetched(r.path)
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

/**
 * One Console entry per repository that did something worth reading, flags on skipped/failed rows,
 * one toast. `cancelled`: the user stopped the run (the repositories it didn't do are skipped).
 */
function report(title: string, res: BulkResult[], cancelled: boolean) {
  for (const r of res) {
    if (r.outcome === 'error' || r.outcome === 'skipped') app.bulkNotes[r.path] = r
    if (!isQuiet(r)) logConsole(outcomeTitle(r.outcome, { title, repo: repoName(r.path) }), r.message, r.outcome !== 'error', r.path)
  }
  const quiet = res.filter(isQuiet)
  if (quiet.length) {
    const qp = { title, count: quiet.length }
    const quietTitle = quiet[0].outcome === 'fetched' ? t('actions.bulkQuietFetched', qp) : t('actions.bulkQuietUpToDate', qp)
    logConsole(quietTitle, quiet.map((r) => `${repoName(r.path)}  ${r.message}`.trim()).join('\n'), true, '')
  }
  const { kind, text } = bulkToast(title, res, cancelled)
  toast(kind, text)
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
 * each linked worktree the sidebar shows (each has its own branch), and its local branches that aren't
 * checked out and are only behind. Skipped: detached, no upstream,
 * merge/rebase in progress, diverged.
 */
export async function pullWorkspace(section: string | null = null) {
  const { sec, repos } = bulkScope(section)
  if (!repos.length) return
  const title = sec ? t('actions.pullSectionTitle', { section: sec.name }) : t('actions.pullAllTitle')
  const groups: PullGroup[] = repos.map((r) => ({ repo: r, worktrees: visibleWorktrees(r).map((w) => w.path), branches: true }))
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
  await runBulk(t('actions.pullRepo', { repo: repoName(path) }), [path], (run) =>
    api.pullRepos(run, [{ repo: path, worktrees: [], branches: false }]),
  )
}

// ───────── push ─────────

/** IDEA-style push dialog: shows outgoing commits before pushing. Whether the branch was pushed. */
export async function pushDialog(branch: string | null = null, presetForce = false): Promise<boolean> {
  const r = repo()
  if (!r) return false
  const st = app.status
  const br = branch ?? st?.branch
  if (!br) {
    toast('error', t('actions.pushDetached'))
    return false
  }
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
    if (!remotes) return false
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
  if (!res) return false
  return res.force ? forcePush(r, br, !!res.tags) : pushOp(r, br, !!res.tags)
}

/**
 * Force push `br` from the Push dialog: the remote branch is fetched, and the commits a force push
 * deletes from it are listed for the user to confirm (nothing to confirm when there are none). The
 * push is pinned to that fetched tip, not to the remote-tracking branch, which an auto fetch or
 * another program may have moved to commits the user never saw.
 */
async function forcePush(r: string, br: string, tags: boolean): Promise<boolean> {
  const d = await diagnosePush(r, br)
  if (!d) return false
  if (d.remoteOnlyCount) {
    const p = { target: d.target, branch: br, count: d.remoteOnlyCount }
    const message = t('actions.hasCommits', p) + '\n\n' + forceHint(d, br)
    if (!(await confirm(t('actions.forcePush'), message, t('actions.forcePush'), true, remoteOnlyText(d)))) return false
  }
  return pushOp(r, br, tags, d.remoteTip)
}

/** Fetch the remote branch a push of `br` goes to and compare (api.pushDiagnosis). */
const diagnosePush = (r: string, br: string) =>
  op(t('actions.opPushDiagnose', { branch: br }), (x, cancel) => api.pushDiagnosis(x, br, cancel), { repo: r, cancellable: true })

/** The commits only the remote branch has, one per line with their authors. */
function remoteOnlyText(d: PushDiagnosis) {
  const more = d.remoteOnlyCount - d.remoteOnly.length
  return (
    d.remoteOnly.map((c) => `${short(c.hash)}  ${c.author}  ${c.subject}`).join('\n') +
    (more > 0 ? '\n' + t('actions.pushMoreCommits', { count: more }) : '')
  )
}

/** What a force push of `br` does to the commits only the remote branch has: all the user's own, or others' too. */
const forceHint = (d: PushDiagnosis, br: string) =>
  t(d.allMine ? 'actions.pushHintForceMine' : 'actions.pushHintForceTheirs', { target: d.target, branch: br })

/** The push rejections the push flow explains in a dialog instead of an error toast (pushRejected). */
const PUSH_REJECTED: ErrorCode[] = ['push-diverged', 'push-stale-lease', 'push-remote-rejected']

/** Push branch `br` of repository `r` (not the active one: another may be selected while the push
 *  flow runs); `expected`: a force push, pinned to that commit (api.push).
 *  Whether it was pushed, here or by a Force Push from the rejection dialog. */
async function pushOp(r: string, br: string, tags: boolean, expected: string | null = null): Promise<boolean> {
  const out = await opOutcome(t('actions.pushTitle', { branch: br }), (x, cancel) => api.push(x, br, tags, expected, cancel), {
    repo: r,
    success: t('actions.pushed', { branch: br }),
    cancellable: true,
    expect: PUSH_REJECTED,
  })
  if (out?.ok) return true
  if (out?.code && PUSH_REJECTED.includes(out.code)) return pushRejected(r, br, tags, out.err, out.code)
  return false
}

/**
 * A push the remote refused. The server's own refusal is only shown (forcing doesn't help). Else the
 * branch pushed to is fetched and its commits that `br` lacks listed, with Pull (current branch only)
 * and Force Push (not on a protected branch), which is pinned to the fetched tip: a commit pushed
 * after this dialog showed makes it fail (and come back here) rather than be deleted unseen.
 */
async function pushRejected(r: string, br: string, tags: boolean, err: string, code: ErrorCode): Promise<boolean> {
  const title = t('actions.pushRejectedTitle', { branch: br })
  if (code === 'push-remote-rejected') {
    await dialog({ title, message: t('actions.pushServerRefused'), detail: err, ok: t('common.close'), cancel: null })
    return false
  }
  const d = await diagnosePush(r, br)
  if (!d) return false
  const rebase = app.config.settings.pullRebase
  // no tip: the branch was deleted from the remote meanwhile
  const canPull = r === repo() && br === app.status?.branch && !!d.remoteTip
  const canForce = !d.protected
  const pullLabel = t(rebase ? 'actions.opPullRebase' : 'actions.opPullMerge')
  const force = { label: t('actions.forcePush'), danger: true }
  const main = canPull ? { label: pullLabel } : canForce ? force : null
  const res = await dialog({
    title,
    message: rejectionText(d, code, br, canPull, rebase),
    detail: remoteOnlyText(d) || undefined,
    ok: main?.label ?? t('common.close'),
    danger: main === force,
    cancel: main ? undefined : null,
    alt: canPull && canForce ? force : undefined,
  })
  if (!res || !main) return false
  if (res.alt || main === force) return pushOp(r, br, tags, d.remoteTip)
  // the branch pushed to, which may not be the upstream (a new branch whose name was taken)
  const target = app.branches.find((b) => b.kind === 'remote' && b.name === d.target)
  await (target ? pullBranch(target) : pull())
  return false // pulled: what was to be pushed still is
}

/** Why the push of `br` was rejected (`code`, looked into by pushDiagnosis), and what Pull and Force Push would do. */
function rejectionText(d: PushDiagnosis, code: ErrorCode, br: string, canPull: boolean, rebase: boolean) {
  const p = { target: d.target, branch: br, count: d.remoteOnlyCount }
  let why: string
  if (!d.remoteTip) why = t('be.workspace.upstreamGone', { branch: br })
  else if (!d.remoteOnlyCount) why = t('actions.pushRemoteMoved', p)
  else if (code === 'push-stale-lease') why = t('actions.pushStaleLease', p)
  else why = t('actions.pushDiverged', p)
  let pullHint = ''
  if (canPull) pullHint = t(rebase ? 'actions.pushHintPullRebase' : 'actions.pushHintPullMerge', p)
  else if (d.remoteTip) pullHint = t('actions.pushHintCheckout', p)
  let force = ''
  if (d.protected) force = t('be.protect.forcePush', { branch: d.target })
  else if (d.remoteOnlyCount) force = forceHint(d, br)
  return [why, pullHint, force].filter(Boolean).join('\n\n')
}

/** Whether `name` is a protected remote branch (a remote's main, master or default branch, e.g. origin/main). */
const isProtectedBranch = (name: string | null | undefined) =>
  !!name && app.branches.some((x) => x.kind === 'remote' && x.name === name && x.protected)

// ───────── remotes ─────────

type Remotes = { list: string[]; def: string }
/**
 * The repository's remotes and the one to preselect (origin, else the first). With `none`, having
 * no remote instead asks that question (offering to add one) and returns null.
 */
export async function loadRemotes(): Promise<Remotes>
export async function loadRemotes(none: string): Promise<Remotes | null>
export async function loadRemotes(none?: string): Promise<Remotes | null> {
  const list = await api.remoteNames(repo() ?? '').catch(() => [] as string[])
  if (!list.length && none) {
    if (await confirm(t('actions.noRemoteTitle'), none, t('actions.addRemoteEllipsis'))) await addRemote()
    return null
  }
  return { list, def: list.includes('origin') ? 'origin' : list[0] }
}

/** Ask for a remote (origin preselected); offers to add one when there is none. null = cancelled. */
export async function pickRemote(title: string, message: string, ok: string, danger = false) {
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
