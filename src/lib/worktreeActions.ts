// Linked worktrees: create, review, finish (also the main worktree's branch), remove, lock, move and prune them.
import {
  api,
  type BranchInfo,
  type FinishMethod,
  type FinishPlan,
  type FinishResult,
  type RepoStatus,
  type Worktree,
  type WorktreeMode,
} from './api'
import {
  app,
  op,
  opOutcome,
  dialog,
  confirm,
  promptText,
  repo,
  toast,
  openWorktree,
  forgetRepoPath,
  saveConfig,
  openCompare,
  type Field,
} from './store.svelte'
import { t, type Key } from './i18n'
import { mapRepos } from './sections'
import { samePath, joinPath, parentDir, resolvePath, repoName } from './paths'
import { short, revLabel, splitRemote, deletableUpstream } from './ui'
import { repoConfigKey, withRepoEntry } from './repoConfig'
import { squashMessage } from './squashMessage'
import { baseBranch, deleteBranchNamed } from './actions'
import { fetchRemotes } from './syncActions'

// ───────── create and review ─────────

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
  /** the branch to make or check out, and what it (or the detached HEAD) starts at */
  const chosen = (v: Record<string, any>) => {
    if (v.mode === 'new') return { branch: String(v.name ?? '').trim(), start: String(v.start) }
    if (v.mode === 'existing') return { branch: String(v.existing), start: '' }
    if (v.mode === 'detached') return { branch: '', start: String(v.revision) }
    const remote = app.branches.find((b) => b.kind === 'remote' && b.name === v.remote) ?? { name: String(v.remote) }
    return { branch: String(v.localName ?? '').trim() || splitRemote(remote).branch, start: remote.name }
  }
  const folderName = (v: Record<string, any>) => {
    const { branch, start } = chosen(v)
    const tail =
      v.mode !== 'detached' ? branch : start === 'HEAD' ? 'detached' : revLabel(start).replace(/^refs\/(heads|remotes|tags)\//, '')
    return `${base}-${slug(tail) || 'worktree'}`
  }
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
      // one mode's fields show at a time
      { key: 'name', label: t('actions.branchName'), type: 'text', placeholder: 'feature/…', show: (v) => v.mode === 'new' },
      { key: 'start', label: t('actions.wtStart'), type: 'ref', refs: 'any', value: from?.name ?? 'HEAD', show: (v) => v.mode === 'new' },
      {
        key: 'existing',
        label: t('actions.wtLocalBranch'),
        type: 'ref',
        refs: 'local',
        value: kind === 'local' || branchExists(local) ? local : '',
        show: (v) => v.mode === 'existing',
      },
      {
        key: 'remote',
        label: t('actions.wtRemoteBranch'),
        type: 'ref',
        refs: 'remote',
        value: kind === 'remote' ? from!.name : '',
        show: (v) => v.mode === 'remote',
      },
      { key: 'localName', label: t('actions.wtLocalName'), type: 'text', show: (v) => v.mode === 'remote' },
      {
        key: 'revision',
        label: t('actions.wtRevision'),
        type: 'ref',
        refs: 'any',
        value: from?.name ?? 'HEAD',
        show: (v) => v.mode === 'detached',
      },
      {
        key: 'path',
        label: t('actions.wtFolder'),
        type: 'folder',
        placeholder: joinPath(parentDir(main), `${base}-…`),
        name: folderName,
      },
      {
        key: 'copy',
        label: t('actions.wtCopy'),
        type: 'text',
        value: app.config.worktreeCopy[repoConfigKey(r)] ?? '',
        placeholder: '.env  *.local.yml  .idea/',
      },
      { key: 'open', label: t('actions.wtOpen'), type: 'checkbox', value: true },
    ],
    ok: t('actions.createWorktree'),
  })
  if (!res) return
  const m = res.mode as WorktreeMode
  if ((m === 'existing' && !res.existing) || (m === 'remote' && !res.remote)) return toast('error', t('actions.chooseBranch'))
  const { branch, start } = chosen(res)
  if (m === 'new' && !branch) return toast('error', t('actions.enterBranchName'))
  // git runs in the repository, so a typed relative folder is taken from there; copy and open need it too
  const typed = String(res.path ?? '').trim()
  const path = typed ? resolvePath(r, typed) : joinPath(parentDir(main), folderName(res))
  // remembered per repository, also when cleared
  const copy = String(res.copy ?? '').trim()
  if (copy !== (app.config.worktreeCopy[repoConfigKey(r)] ?? '')) {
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

// ───────── update from the base branch ─────────

/**
 * Update from Base…: bring the base branch's new commits (the base as Review Changes uses it) into
 * the branch checked out at `path`, by rebase or merge. The remotes are fetched first, so that it is
 * the base branch as it is now. When it stops at a conflict, the checkout is opened: its banner
 * has Continue and Abort.
 */
export async function updateFromBase(path: string) {
  let base: string | null, st: RepoStatus
  try {
    ;[base, st] = await Promise.all([baseBranch(path), api.status(path)])
  } catch (e) {
    return toast('error', String(e))
  }
  if (!base) return toast('error', t('actions.updateNoBase'))
  if (st.state.kind) return toast('error', t('actions.finishCurrentFirst'))
  if (!st.branch) return toast('error', t('be.remote.detached'))
  const branch = st.branch
  if (!(await fetchRemotes(path))) return
  let incoming: string[]
  try {
    incoming = await api.incomingSubjects(path, 'HEAD', base)
  } catch (e) {
    return toast('error', String(e))
  }
  if (!incoming.length) return toast('success', t('be.workspace.upToDate', { branch, upstream: base }))
  const res = await dialog({
    title: t('actions.updateFromBaseTitle', { branch, base }),
    message:
      t('actions.hasCommits', { target: base, branch, count: incoming.length }) + '\n\n' + t('actions.updateMethodsHelp', { branch }),
    detail: incoming.toReversed().join('\n'),
    fields: [
      {
        key: 'method',
        label: t('actions.method'),
        type: 'select',
        value: app.config.settings.pullRebase ? 'rebase' : 'merge',
        options: [
          { value: 'merge', label: t('actions.opMerge', { rev: base }) },
          { value: 'rebase', label: t('actions.opRebaseOnto', { rev: base }) },
        ],
      },
    ],
    ok: t('actions.update'),
  })
  if (!res) return
  // a terminal or an agent may have checked out another branch there since
  const now = await api.status(path).catch(() => null)
  if (now?.branch !== branch) return toast('error', t('actions.updateBranchChanged', { worktree: repoName(path), branch }))
  const rebase = res.method === 'rebase'
  const done = await op(
    t(rebase ? 'actions.opRebaseOnto' : 'actions.opMerge', { rev: base }),
    (x) => (rebase ? api.rebase(x, base) : api.merge(x, base)),
    { repo: path, success: t('actions.updatedFrom', { branch, upstream: base }) },
  )
  if (done !== undefined) return
  const stopped = await api.status(path).catch(() => null)
  if (!stopped?.state.kind) return
  app.worktreesOpen = false // started from the Worktrees panel, which covers the banner
  if (!samePath(path, repo() ?? '')) await showCheckout(path)
}

/** Show the checkout at `path` in the Commit tab: its changes, and the banner of a merge or rebase it is in. */
async function showCheckout(path: string) {
  if (!samePath(repo() ?? '', path)) await openWorktree(path)
  app.view = 'commit'
}

// ───────── finish a worktree ─────────

/** How each method of Finish Worktree is named: in the dialog, as the Console title, when it stopped and when it is done. */
const FINISH_TEXTS: Record<FinishMethod, { label: Key; opTitle: Key; stopped: Key; stoppedAgain: Key; done: Key }> = {
  merge: {
    label: 'actions.methodMerge',
    opTitle: 'actions.opFinishMerge',
    stopped: 'actions.stoppedMerge',
    stoppedAgain: 'actions.stoppedAgain',
    done: 'actions.doneMerged',
  },
  squash: {
    label: 'actions.methodSquash',
    opTitle: 'actions.opFinishSquash',
    stopped: 'actions.stoppedSquash',
    stoppedAgain: 'actions.stoppedAgain',
    done: 'actions.doneSquashed',
  },
  rebase: {
    label: 'actions.methodRebase',
    opTitle: 'actions.opFinishRebase',
    stopped: 'actions.stoppedRebase',
    stoppedAgain: 'actions.stoppedAgainRebase',
    done: 'actions.doneRebased',
  },
}

/** What the Finish Worktree dialogs settled on. */
interface FinishChoice {
  /** the plan (finish_plan) for `target` */
  plan: FinishPlan
  branch: string
  target: string
  method: FinishMethod
  noFf: boolean
  remove: boolean
  deleteBranch: boolean
  push: boolean
  /** the squash commit's message; '' for the other methods */
  message: string
}

/**
 * Can a checkout on `branch` be finished? A linked worktree always; the main worktree (Finish
 * Branch) not on a detached HEAD, nor on a main line: `base` (the repository's base branch) or its
 * local branch, main or master.
 */
export const canFinish = (
  linked: boolean,
  branch: string | null | undefined,
  base: { name: string; remote?: string | null } | null | undefined,
) => linked || (!!branch && !!base && !['main', 'master', base.name, splitRemote(base).branch].includes(branch))

/** "Finish Worktree", or "Finish Branch" for the main worktree, which is not removed. */
const finishName = (p: FinishPlan) => t(p.isMain ? 'actions.finishBranch' : 'actions.finishWorktree')

/** Where the target is updated, for the dialogs. */
function finishWhere(p: FinishPlan) {
  const target = p.target ?? ''
  if (p.isMain) return t('actions.finishBranchWhere', { checkout: repoName(p.worktree), branch: p.branch ?? '' })
  if (p.targetCheckout) return t('actions.finishWhereCheckedOut', { target, checkout: repoName(p.targetCheckout) })
  if (p.mainProblem) return t('actions.finishWhereMainProblem', { target, problem: p.mainProblem })
  return p.mainBranch
    ? t('actions.finishWhereMain', { target, mainBranch: p.mainBranch })
    : t('actions.finishWhereMainDetached', { target })
}

/** Show why a worktree can't be finished; with uncommitted changes, offer to open it to commit. */
async function finishRefused(path: string, p: FinishPlan, reasons: string[]) {
  const message = t('actions.cantFinish', {
    worktree: (p.isMain && p.branch) || repoName(path),
    reasons: reasons.map((r) => `• ${r}`).join('\n'),
  })
  if (p.dirty && p.problems.length === 1) {
    if (await confirm(finishName(p), message, t('actions.openToCommit'))) await showCheckout(path)
  } else await dialog({ title: finishName(p), message, ok: t('common.ok'), cancel: null })
}

/**
 * Finish Worktree: land a linked worktree's branch on a target branch (default: the local base
 * branch) by merge, squash or rebase + fast-forward, then remove the worktree, delete the branch
 * and push the target as chosen. Everything is checked first (see finish_plan); a conflict stops
 * with the checkout left in its merge / rebase state for the banner, keeping worktree and branch.
 * The main worktree (Finish Branch) is switched to the target instead of removed.
 */
export async function finishWorktree(path: string) {
  app.worktreesOpen = false
  const options = await askFinishOptions(path)
  const choice = options && (await confirmFinish(path, options))
  if (!choice) return
  const result = await runFinish(path, choice)
  if (!result) return
  if (result.stopped) await explainFinishStopped(result.stopped, choice)
  else await cleanUpAfterFinish(path, choice, result)
}

/** The Finish Worktree dialog, after checking the worktree can be finished at all. null: it can't, or cancelled. */
async function askFinishOptions(path: string): Promise<Omit<FinishChoice, 'message'> | null> {
  let plan: FinishPlan
  try {
    plan = await api.finishPlan(path, null)
  } catch (e) {
    toast('error', String(e))
    return null
  }
  if (plan.problems.length) {
    await finishRefused(path, plan, plan.problems)
    return null
  }
  const branch = plan.branch!
  const targets = plan.branches.filter((b) => b !== branch)
  if (!targets.length) {
    await finishRefused(path, plan, [t('actions.noOtherBranch', { branch })])
    return null
  }
  // no usable default (e.g. the base branch has no local branch): the user chooses, nothing is preselected
  const target = plan.target && targets.includes(plan.target) ? plan.target : ''
  const warn = plan.targetProblems.length ? `\n\n⚠ ${plan.targetProblems.join('\n⚠ ')}` : ''
  const res = await dialog({
    title: plan.isMain ? t('actions.finishBranchTitle', { branch }) : t('actions.finishWorktreeTitle', { worktree: repoName(path) }),
    message:
      (plan.target
        ? t('actions.finishLand', { branch, count: plan.ahead, target: plan.target })
        : t('actions.finishLandNoTarget', { branch, count: plan.ahead })) +
      '\n' +
      t('actions.finishMethodsHelp', { branch }) +
      '\n\n' +
      (plan.target ? finishWhere(plan) + '\n' : '') +
      t(plan.isMain ? 'actions.finishBranchConflictNote' : 'actions.finishConflictNote') +
      warn,
    detail: plan.subjects.length ? plan.subjects.join('\n') : undefined,
    fields: [
      {
        key: 'target',
        label: t('actions.targetBranch'),
        type: 'ref',
        value: target,
        refs: targets.map((b) => ({ value: b, label: b === plan.base ? t('actions.baseBranchOption', { branch: b }) : b })),
      },
      {
        key: 'method',
        label: t('actions.method'),
        type: 'select',
        value: 'merge',
        options: (['merge', 'squash', 'rebase'] as FinishMethod[]).map((m) => ({ value: m, label: t(FINISH_TEXTS[m].label) })),
      },
      { key: 'noFf', label: t('actions.finishNoFf'), type: 'checkbox', value: true },
      ...(plan.isMain ? [] : [{ key: 'remove', label: t('actions.finishRemove'), type: 'checkbox' as const, value: true }]),
      { key: 'deleteBranch', label: t('actions.finishDeleteBranch', { branch }), type: 'checkbox', value: true },
      { key: 'push', label: t('actions.finishPush'), type: 'checkbox', value: false },
    ],
    ok: t('actions.continueEllipsis'),
  })
  if (!res) return null
  if (!res.target) {
    toast('error', t('actions.chooseTarget'))
    return null
  }
  return {
    plan,
    branch,
    target: String(res.target),
    method: res.method as FinishMethod,
    noFf: !!res.noFf,
    remove: !!res.remove,
    deleteBranch: !!res.deleteBranch,
    push: !!res.push,
  }
}

/**
 * Check the options against the plan for the target chosen, and ask what they still need: the
 * squash commit's message, or whether the main worktree may check out the target. null: they can't
 * be done, or cancelled.
 */
async function confirmFinish(path: string, options: Omit<FinishChoice, 'message'>): Promise<FinishChoice | null> {
  const { branch, target, method, noFf, remove } = options
  let { plan, deleteBranch } = options
  if (target !== plan.target) {
    try {
      plan = await api.finishPlan(path, target)
    } catch (e) {
      toast('error', String(e))
      return null
    }
  }
  const reasons = [...plan.problems, ...plan.targetProblems]
  if (reasons.length) {
    await finishRefused(path, plan, reasons)
    return null
  }
  if (remove && plan.locked) {
    toast('error', t('actions.worktreeLockedUntick', { worktree: repoName(path) }))
    return null
  }
  // git deletes no branch that is checked out: the main worktree stays on it when another one has the target
  if (deleteBranch && (plan.isMain ? !!plan.targetCheckout : !remove)) {
    deleteBranch = false
    toast('info', t('actions.branchKept', { branch }))
  }
  // decided by the backend (finish_plan), which does what it says
  const checkoutMain = method === 'merge' ? (noFf ? plan.mainCheckout.mergeNoFf : plan.mainCheckout.merge) : plan.mainCheckout[method]
  if (checkoutMain && plan.mainProblem) {
    await finishRefused(path, plan, [t('actions.mainCantCheckout', { target, problem: plan.mainProblem })])
    return null
  }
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
    if (!m) return null
    message = String(m.message ?? '')
    if (!message.trim()) {
      toast('error', t('actions.emptyMessage'))
      return null
    }
  } else if (checkoutMain && !plan.isMain && target !== plan.base) {
    const msg = plan.mainBranch
      ? t('actions.checkoutInMainConfirm', { target, mainBranch: plan.mainBranch })
      : t('actions.checkoutInMainConfirmDetached', { target })
    if (!(await confirm(t('actions.finishWorktree'), msg, t('common.continue')))) return null
  }
  return { ...options, plan, deleteBranch, message }
}

/** Land the branch on the target (finish_worktree). undefined: it failed. */
async function runFinish(path: string, c: FinishChoice) {
  // run the branch and worktree commands from the target's checkout (or the main worktree), never from the worktree itself
  const home = c.plan.targetCheckout ?? c.plan.main
  const cur = repo()
  if (c.remove && home && cur && samePath(cur, path)) await openWorktree(home)
  const title = t(FINISH_TEXTS[c.method].opTitle, { worktree: repoName(path), branch: c.branch, target: c.target })
  // its log is git's output for the Console
  const land = () => api.finishWorktree(path, c.target, c.method, c.noFf, c.message).then((r) => ({ ...r, output: r.log }))
  // started from the sidebar, the active repository may be another one
  return op(title, land, { affects: [path] })
}

/** A conflict stopped it in checkout `where`: show that checkout, and how to go on. */
async function explainFinishStopped(where: string, c: FinishChoice) {
  await showCheckout(where)
  const texts = FINISH_TEXTS[c.method]
  const stopped = t(texts.stopped, { worktree: repoName(where) })
  // stopped by a merge in the main worktree, that one is on the target now: no branch to finish again there
  const onTarget = c.method !== 'rebase' && !c.plan.targetCheckout
  const againKey = !c.plan.isMain ? texts.stoppedAgain : onTarget ? 'actions.stoppedOnTarget' : 'actions.stoppedAgainBranch'
  const again = t(againKey, { branch: c.branch, target: c.target })
  await dialog({
    title: t(c.plan.isMain ? 'actions.finishBranchStopped' : 'actions.finishStopped'),
    message: `${stopped}\n\n${again}`,
    ok: t('common.ok'),
    cancel: null,
  })
}

/** After landing: remove the worktree, delete the branch and push the target as chosen; one toast tells what was done. */
async function cleanUpAfterFinish(path: string, c: FinishChoice, result: FinishResult) {
  const { branch, target } = c
  const at = result.checkout ?? c.plan.main
  const affects = [at ?? path]
  const done = [c.plan.ahead ? t(FINISH_TEXTS[c.method].done, { branch, target }) : t('actions.doneAlreadyHad', { branch, target })]
  let deleteBranch = c.deleteBranch
  if (c.remove && at) {
    if (await removeWorktreeAt(at, path, affects)) {
      forgetRepoPath(path, at)
      done.push(t('actions.doneRemoved'))
    } else {
      deleteBranch = false
      done.push(t('actions.doneKept', { branch }))
    }
  }
  if (deleteBranch && at) {
    const squashed = c.method === 'squash' && c.plan.ahead > 0
    const ok = await op(t('actions.opDeleteBranch', { branch }), () => api.finishDeleteBranch(at, branch, target, squashed), { affects })
    if (ok !== undefined) done.push(t('actions.doneDeleted', { branch }))
  }
  if (c.push) {
    const ok = await op(t('actions.pushTitle', { branch: target }), (x, cancel) => api.push(x, target, false, null, cancel), {
      repo: at ?? path,
      cancellable: true,
    })
    if (ok !== undefined) done.push(t('actions.donePushed', { branch: target }))
  }
  toast('success', done.join(', '))
}

// ───────── remove, lock, move, prune ─────────

/** git worktree remove, run in `main`; offers a force remove when it has local changes. undefined: not removed. */
async function removeWorktreeAt(main: string, path: string, affects?: string[]) {
  const name = repoName(path)
  const out = await opOutcome(t('actions.opRemoveWorktree', { worktree: name }), () => api.worktreeAction(main, 'remove', path), {
    expect: ['worktree-dirty'],
    affects,
  })
  if (out?.ok) return true
  if (
    out?.code !== 'worktree-dirty' ||
    !(await confirm(t('actions.worktreeDirtyTitle'), t('actions.worktreeDirty', { worktree: name }), t('actions.forceRemove'), true))
  )
    return false
  const forced = await op(t('actions.opForceRemoveWorktree', { worktree: name }), () => api.worktreeAction(main, 'force-remove', path), {
    affects,
  })
  return forced !== undefined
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
  if (!(await removeWorktreeAt(main, w.path))) return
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
export async function removeWorktreeOf(b: BranchInfo) {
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
  const res = await dialog({
    title: t('actions.moveWorktreeTitle'),
    fields: [{ key: 'to', label: t('actions.newFolder'), type: 'folder', value: w.path, name: () => repoName(w.path) }],
    ok: t('actions.move'),
  })
  const to = String(res?.to ?? '').trim()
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
